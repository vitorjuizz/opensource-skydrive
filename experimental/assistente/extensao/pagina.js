// Reads and moves one page for the assistant of this computer. It only answers the
// background of this extension, and sends nothing by itself.
(() => {
  if (globalThis.__ossk) return
  globalThis.__ossk = true
  const MOST = 1200, FAR = 160
  const doc = Math.round(performance.timeOrigin * 10) % 1e9 | 0
  const known = new Map(), numbers = new WeakMap()
  let next = 1

  const number = element => {
    let id = numbers.get(element)
    if (!id) {
      id = next++
      numbers.set(element, id)
      known.set(id, new WeakRef(element))
      if (known.size > 20000) for (const [old, ref] of known) if (!ref.deref()?.isConnected) known.delete(old)
    }
    return id
  }
  const tidy = (text, most = 200) => (text || '').replace(/\s+/g, ' ').trim().slice(0, most)
  const kids = element => element.shadowRoot ? [...element.shadowRoot.children, ...element.children] : element.tagName === 'SLOT' ? element.assignedElements() : element.children

  const TYPES = { checkbox: 'CheckBox', radio: 'RadioButton', submit: 'Button', button: 'Button', reset: 'Button', image: 'Button', file: 'Button', range: 'Slider', color: 'Button' }
  const ROLES = {
    button: 'Button', link: 'Hyperlink', checkbox: 'CheckBox', switch: 'CheckBox', menuitemcheckbox: 'CheckBox', radio: 'RadioButton', menuitemradio: 'RadioButton', tab: 'TabItem', menuitem: 'MenuItem',
    option: 'ListItem', listitem: 'ListItem', row: 'DataItem', gridcell: 'DataItem', treeitem: 'TreeItem', textbox: 'Edit', searchbox: 'Edit', combobox: 'ComboBox', slider: 'Slider',
  }
  // What only organizes the page needs a sign that it takes a click.
  const LOOSE = new Set(['option', 'listitem', 'row', 'gridcell', 'treeitem'])

  const role = (element, style) => {
    const tag = element.tagName, said = element.getAttribute('role')
    if (tag === 'INPUT') return said === 'combobox' ? 'Edit' : TYPES[element.type] || (element.type === 'hidden' ? null : 'Edit')
    if (tag === 'TEXTAREA' || element.isContentEditable && !element.parentElement?.isContentEditable) return 'Edit'
    if (tag === 'SELECT') return 'ComboBox'
    if (said && ROLES[said] && (!LOOSE.has(said) || style.cursor === 'pointer' || element.tabIndex >= 0 || element.onclick || element.onmousedown)) return ROLES[said]
    if (tag === 'A' && element.href) return 'Hyperlink'
    if (tag === 'BUTTON' || tag === 'SUMMARY') return 'Button'
    if (tag === 'OPTION' || tag === 'LABEL' || element.isContentEditable) return null
    const pointer = style.cursor === 'pointer' && getComputedStyle(element.parentElement || element).cursor !== 'pointer'
    if (pointer || element.onclick || element.hasAttribute('onclick') || (element.tabIndex >= 0 && element.hasAttribute('tabindex') && tag !== 'BODY' && tag !== 'MAIN' && !element.querySelector('a,button,input'))) return tag === 'LI' ? 'ListItem' : tag === 'IMG' ? 'Image' : 'Custom'
    return null
  }

  const secret = element => element.type === 'password' || /password|one-time/.test(element.autocomplete || '')
  // A card, a code: the name is told, and what is written is not.
  const quiet = element => secret(element) || /^cc-/.test(element.autocomplete || '') || /cvv|cvc|card.?num|cartao|senha|passw|otp|token/i.test(`${element.name || ''} ${element.id || ''}`)

  const name = (element, kind) => {
    const by = element.getAttribute('aria-labelledby')
    let text = by && tidy(by.split(/\s+/).map(id => element.getRootNode().getElementById?.(id)?.textContent || '').join(' '))
    text ||= tidy(element.getAttribute('aria-label'))
    const field = kind === 'Edit' || kind === 'ComboBox' || kind === 'CheckBox' || kind === 'RadioButton' || kind === 'Slider'
    if (!text && element.labels?.length) text = tidy(element.labels[0].innerText)
    if (!text && element.tagName === 'INPUT' && kind === 'Button') text = tidy(element.value || element.alt)
    if (!text && !(field && element.tagName !== 'DIV' && element.tagName !== 'SPAN' && element.tagName !== 'BUTTON') && kind !== 'Edit') text = tidy(element.innerText || element.textContent)
    text ||= tidy(element.alt || element.title || element.placeholder || element.getAttribute('aria-placeholder') || element.dataset?.placeholder)
    if (!text) {
      const inner = element.querySelector('[aria-label],[title],img[alt],svg title')
      text = tidy(inner?.getAttribute('aria-label') || inner?.getAttribute('title') || inner?.getAttribute('alt') || inner?.textContent)
    }
    // An X that is only a drawing.
    if (!text && !field) {
      const icon = element.querySelector('[data-icon],[data-testid],svg,i,span')
      const signs = `${element.id} ${element.getAttribute('class') || ''} ${element.dataset?.testid || ''} ${icon?.getAttribute('class') || ''} ${icon?.getAttribute('data-icon') || ''} ${icon?.getAttribute('data-testid') || ''}`
      if (/(^|[^a-z])(close|closer|fechar|dismiss)([^a-z]|$)/i.test(signs.replace(/([a-z])([A-Z])/g, '$1 $2'))) text = 'Fechar'
    }
    if (!text && field) text = tidy(element.name || element.id)
    return text
  }

  const box = element => {
    const r = element.getBoundingClientRect()
    return [Math.round(r.left), Math.round(r.top), Math.round(r.width), Math.round(r.height)]
  }
  const inside = ([x, y, w, h]) => w > 1 && h > 1 && x < innerWidth && y < innerHeight && x + w > 0 && y + h > 0
  const middle = ([x, y, w, h]) => [(Math.max(x, 0) + Math.min(x + w, innerWidth)) / 2, (Math.max(y, 0) + Math.min(y + h, innerHeight)) / 2]
  const at = (x, y) => {
    let hit = document.elementFromPoint(x, y)
    while (hit?.shadowRoot) {
      const deeper = hit.shadowRoot.elementFromPoint(x, y)
      if (!deeper || deeper === hit) break
      hit = deeper
    }
    return hit
  }
  // What is under a box that has to be answered first cannot be used.
  const covered = (element, place) => {
    if (!inside(place)) return false
    const over = at(...middle(place))?.closest?.('dialog,[role=dialog],[role=alertdialog],[aria-modal=true]')
    return !!over && !over.contains(element) && !element.contains(over)
  }
  const state = (element, kind) => {
    if (kind !== 'CheckBox' && kind !== 'RadioButton') return undefined
    if (element.tagName === 'INPUT') return element.checked
    const said = element.getAttribute('aria-checked') ?? element.getAttribute('aria-selected')
    return said === null ? undefined : said === 'true'
  }
  const written = element => tidy(element.tagName === 'SELECT' ? element.selectedOptions[0]?.text : 'value' in element ? element.value : element.innerText, 600)

  const read = () => {
    const list = [], far = [], start = performance.now()
    const add = (element, kind, place, text, to = list) => {
      const one = { n: number(element), r: kind, t: text, b: place }
      const on = state(element, kind)
      if (on !== undefined) one.c = on
      if (kind === 'Edit' || kind === 'ComboBox') {
        if (secret(element)) one.s = 1
        else if (!quiet(element)) one.v = written(element)
      }
      if (kind === 'Hyperlink') one.h = element.href?.slice(0, 1500)
      if (element.disabled || element.getAttribute('aria-disabled') === 'true') one.d = 1
      to.push(one)
    }
    const walk = (element, held) => {
      if (list.length >= MOST || performance.now() - start > 400) return
      const tag = element.tagName
      if (/^(SCRIPT|STYLE|NOSCRIPT|TEMPLATE|HEAD|LINK|META|IFRAME)$/i.test(tag)) return
      // A box that a page draws by itself keeps the real one hidden: its label is what is seen.
      if (tag === 'LABEL' && /^(checkbox|radio)$/.test(element.control?.type)) {
        const real = element.control, place = box(element)
        const small = real.getBoundingClientRect()
        if (inside(place) && (small.width < 4 || !real.checkVisibility?.({ opacityProperty: true, visibilityProperty: true }))) add(real, TYPES[real.type], place, name(real, 'CheckBox') || tidy(element.innerText))
      }
      if (tag !== 'SLOT' && !element.checkVisibility?.({ visibilityProperty: true })) {
        // Nothing of it is seen, unless a part of it says otherwise.
        if (getComputedStyle(element).visibility !== 'hidden') return
        for (const child of kids(element)) walk(child, held)
        return
      }
      const style = getComputedStyle(element)
      const kind = tag === 'SVG' || tag === 'svg' ? null : role(element, style)
      let mine = held
      if (kind) {
        const place = box(element)
        if (inside(place) && !(style.opacity === '0' && element.labels?.length) && !covered(element, place)) {
          const text = name(element, kind)
          if (text || kind === 'Edit' || kind === 'Button' || kind === 'CheckBox') {
            add(element, kind, place, text)
            mine = kind !== 'ListItem' && kind !== 'DataItem' && kind !== 'Custom' ? 'whole' : 'part'
          }
        } else if (far.length < FAR && place[2] > 1 && place[3] > 1 && kind !== 'Custom' && !covered(element, place)) {
          // Out of sight, at the end of the list: it can be used without scrolling first.
          const text = name(element, kind)
          if (text) add(element, kind, place, text, far)
        }
        if (kind === 'Edit' || kind === 'ComboBox') return
      }
      if (!mine && tag !== 'svg') {
        let text = ''
        for (const node of element.childNodes) if (node.nodeType === 3) text += node.data
        if (text.trim().length > 1) {
          const place = box(element)
          const simple = !element.querySelector('a,button,input,select,textarea,[role],[onclick],[tabindex],div,p,li,ul,table')
          if (inside(place) && !covered(element, place)) list.push({ n: number(element), r: 'Text', t: tidy(simple ? element.innerText : text, 300), b: place })
          // Its words are told; a button without words may still be inside.
          if (simple) mine = 'part'
        }
        if (tag === 'IMG' && element.alt) {
          const place = box(element)
          if (inside(place)) list.push({ n: number(element), r: 'Image', t: tidy(element.alt), b: place })
        }
      }
      if (mine === 'whole' && !element.querySelector('button,input,select,textarea,a,[role=button]')) return
      for (const child of kids(element)) walk(child, mine)
    }
    if (document.body) walk(document.body, null)
    return { doc, url: location.href, title: document.title, w: innerWidth, h: innerHeight, dpr: devicePixelRatio, ready: document.readyState, list: list.concat(far), ms: Math.round(performance.now() - start) }
  }

  // Chrome holds the clock of a page that nobody sees: there, messages count the time.
  const later = (act, ms) => {
    if (!document.hidden) return void setTimeout(act, ms)
    const end = performance.now() + ms, line = new MessageChannel()
    line.port1.onmessage = () => {
      if (performance.now() < end) return line.port2.postMessage(0)
      line.port1.close()
      act()
    }
    line.port2.postMessage(0)
  }
  const wait = ms => new Promise(done => later(done, ms))
  // Ends when the page changes, or when the time is over.
  const change = (act, most) => new Promise(done => {
    let changed = false
    const eyes = new MutationObserver(() => {
      if (changed) return
      changed = true
      // What changes together arrives together.
      later(end, 25)
    })
    const end = () => {
      eyes.disconnect()
      done(changed)
    }
    eyes.observe(document, { subtree: true, childList: true, attributes: true, characterData: true })
    act()
    later(end, most)
  })

  const find = (message) => {
    if (message.doc !== doc) throw 'a página mudou'
    const element = known.get(message.n)?.deref()
    if (!element?.isConnected) throw 'a tela mudou'
    return element
  }
  const show = element => {
    const place = box(element)
    if (!inside(place) || place[1] < 0 || place[1] + place[3] > innerHeight) element.scrollIntoView({ block: 'center', inline: 'nearest', behavior: 'instant' })
    return box(element)
  }

  const press = async element => {
    if (element.disabled || element.getAttribute('aria-disabled') === 'true') throw 'o botão está desativado'
    if (element.type === 'file') throw 'precisa do mouse'
    const [x, y] = middle(show(element))
    const hit = at(x, y)
    const target = hit && element.contains(hit) ? hit : element
    const common = { bubbles: true, cancelable: true, composed: true, view: window, clientX: x, clientY: y, screenX: screenX + x, screenY: screenY + y, button: 0, detail: 1 }
    const mouse = (type, buttons) => target.dispatchEvent(new MouseEvent(type, { ...common, buttons }))
    const pointer = (type, buttons) => target.dispatchEvent(new PointerEvent(type, { ...common, buttons, pointerId: 1, pointerType: 'mouse', isPrimary: true }))
    // Another tab needs the browser: without a hand on the mouse, a page cannot open one.
    let opens = null
    const link = element.closest('a[href]')
    const keep = event => {
      if (!event.defaultPrevented && link && /^https?:/.test(link.href) && link.target && !/^_(self|top|parent)$/.test(link.target)) {
        event.preventDefault()
        opens = link.href
      }
    }
    addEventListener('click', keep, { once: true })
    const changed = await change(() => {
      pointer('pointerover', 0)
      mouse('mouseover', 0)
      mouse('mousemove', 0)
      pointer('pointerdown', 1)
      if (mouse('mousedown', 1)) (element.closest('a[href],button,input,select,textarea,[tabindex],[contenteditable]') || element).focus?.({ preventScroll: true })
      pointer('pointerup', 0)
      mouse('mouseup', 0)
      if (target.tagName === 'svg' || target instanceof SVGElement) mouse('click', 0)
      else target.click()
    }, 220)
    removeEventListener('click', keep)
    return { changed: changed || !!opens, opens }
  }

  const write = async (element, text, whole) => {
    if (element.disabled || element.readOnly) throw 'o campo não aceita texto'
    show(element)
    element.focus({ preventScroll: true })
    if (element.tagName === 'SELECT') {
      const plain = text => text.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase().trim()
      const wanted = plain(text), options = [...element.options].filter(option => !option.disabled)
      const option = options.find(option => plain(option.text) === wanted || plain(option.value) === wanted) || options.find(option => plain(option.text).startsWith(wanted)) || options.find(option => plain(option.text).includes(wanted))
      if (!option) throw `essa lista não tem "${tidy(text, 40)}"; tem: ${options.slice(0, 12).map(option => tidy(option.text, 30)).join(', ')}`
      const set = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set
      set.call(element, option.value)
      element.dispatchEvent(new Event('input', { bubbles: true }))
      element.dispatchEvent(new Event('change', { bubbles: true }))
      await wait(30)
      return { value: written(element), same: element.selectedOptions[0] === option || plain(written(element)) === plain(option.text) }
    }
    if ('value' in element) {
      const kind = element.tagName === 'TEXTAREA' ? HTMLTextAreaElement : HTMLInputElement
      const all = whole || !element.value ? text : element.value + text
      const last = text.slice(-1)
      element.dispatchEvent(new KeyboardEvent('keydown', { key: last, bubbles: true, composed: true }))
      Object.getOwnPropertyDescriptor(kind.prototype, 'value').set.call(element, all)
      element.dispatchEvent(new InputEvent('input', { bubbles: true, composed: true, data: text, inputType: 'insertText' }))
      element.dispatchEvent(new KeyboardEvent('keyup', { key: last, bubbles: true, composed: true }))
      element.dispatchEvent(new Event('change', { bubbles: true }))
      await wait(30)
      const digits = text => text.replace(/[\s.,\-/()]/g, '')
      // A mask puts its own signs between the numbers.
      return { value: quiet(element) ? '' : element.value.slice(0, 600), same: element.value === all || digits(element.value) === digits(all) }
    }
    if (!element.isContentEditable) throw 'só escrevo em campo de texto'
    const range = document.createRange(), choice = getSelection()
    range.selectNodeContents(element)
    if (!whole) range.collapse(false)
    choice.removeAllRanges()
    choice.addRange(range)
    await wait(10)
    document.execCommand('insertText', false, text)
    await wait(60)
    const plain = text => text.replace(/[\s\u200b-\u200f\ufeff]+/g, ' ').trim()
    const now = plain(element.innerText)
    return { value: now.slice(0, 600), same: whole ? now === plain(text) : now.endsWith(plain(text)), rich: true }
  }

  const enter = async element => {
    const target = element || document.activeElement
    if (!target || target.isContentEditable) return { rich: true }
    let kept = false
    const changed = await change(() => {
      const key = type => new KeyboardEvent(type, { key: 'Enter', code: 'Enter', keyCode: 13, which: 13, bubbles: true, cancelable: true, composed: true })
      const go = target.dispatchEvent(key('keydown')) && target.dispatchEvent(key('keypress'))
      target.dispatchEvent(key('keyup'))
      if (go && target.form && target.tagName === 'INPUT') {
        kept = true
        const button = target.form.querySelector('[type=submit],button:not([type])')
        if (button && !button.disabled) button.click()
        else target.form.requestSubmit()
      }
    }, 300)
    return { changed: changed || kept }
  }

  const scroller = () => {
    let element = at(innerWidth / 2, innerHeight / 2)
    while (element) {
      if (element.scrollHeight > element.clientHeight + 8 && /auto|scroll|overlay/.test(getComputedStyle(element).overflowY)) return element
      element = element.parentElement || element.getRootNode().host
    }
    const page = document.scrollingElement
    if (page && page.scrollHeight > innerHeight + 8) return page
    // The largest one, when the middle has none.
    return [...document.querySelectorAll('main,div,section,ul')].filter(element => element.scrollHeight > element.clientHeight + 60 && element.clientHeight > 200 && /auto|scroll/.test(getComputedStyle(element).overflowY)).sort((a, b) => b.clientHeight * b.clientWidth - a.clientHeight * a.clientWidth)[0]
  }
  const scroll = async (pixels, end) => {
    const element = scroller()
    if (!element) throw 'nada para rolar'
    const from = element.scrollTop, to = Math.max(0, Math.min(element.scrollHeight, end === undefined ? from + pixels : end ? element.scrollHeight : 0))
    if (document.hidden || end !== undefined) element.scrollTo({ top: to, behavior: 'instant' })
    else {
      const start = performance.now()
      for (let part = 0; part < 1;) {
        part = Math.min(1, (performance.now() - start) / 160)
        element.scrollTo({ top: from + (to - from) * (1 - (1 - part) ** 3), behavior: 'instant' })
        await wait(8)
      }
    }
    return { moved: Math.abs(element.scrollTop - from) > 1 }
  }

  const ACTS = {
    ler: () => read(),
    clicar: message => press(find(message)),
    marcar: async message => {
      const element = find(message), kind = element.type === 'radio' ? 'RadioButton' : 'CheckBox'
      if (state(element, kind) !== message.on) await press(element)
      await wait(20)
      return { on: state(element, kind) }
    },
    escrever: message => write(find(message), message.text, message.whole),
    enter: message => enter(message.n && find(message)),
    rolar: message => scroll(message.pixels, message.end),
    onde: message => ({ b: show(find(message)) }),
    texto: () => ({ text: (document.body?.innerText || '').slice(0, 60000) }),
  }
  chrome.runtime.onMessage.addListener((message, sender, answer) => {
    if (sender.id !== chrome.runtime.id || !ACTS[message?.op]) return
    Promise.resolve().then(() => ACTS[message.op](message)).then(done => answer({ ok: true, ...done }), why => answer({ ok: false, why: typeof why === 'string' ? why : 'a página recusou' }))
    return true
  })
})()
