// The bridge between the pages and the assistant. It talks only with the program of this
// computer, that Chrome starts by the name below, and never with the internet.
const HOST = 'br.ossk.assistente'
let port = null, again = 0
// Checks that only a person may answer.
const HUMAN = /(^|\.)(recaptcha\.net|hcaptcha\.com|challenges\.cloudflare\.com|arkoselabs\.com|funcaptcha\.com)$/

const connect = () => {
  if (port) return
  clearTimeout(again)
  try {
    port = chrome.runtime.connectNative(HOST)
  } catch {
    return later()
  }
  port.onMessage.addListener(message => {
    const mine = port
    const handle = ACTS[message.op]
    Promise.resolve()
      .then(() => handle ? handle(message) : Promise.reject('pedido desconhecido'))
      .then(done => ({ id: message.id, ok: true, ...done }), why => ({ id: message.id, ok: false, why: typeof why === 'string' ? why : String(why?.message || 'falhou') }))
      .then(answer => { try { mine.postMessage(answer) } catch { } })
  })
  port.onDisconnect.addListener(() => {
    void chrome.runtime.lastError
    port = null
    later()
  })
}
const later = () => { again = setTimeout(connect, 5000) }

const within = (work, ms) => Promise.race([work, new Promise((_, stop) => setTimeout(() => stop('a página demorou'), ms))])
const usable = url => /^(https?|file):/.test(url || '') && !/^https:\/\/(chromewebstore\.google\.com|chrome\.google\.com\/webstore)/.test(url)

const active = async window => {
  const [tab] = await chrome.tabs.query({ windowId: window, active: true })
  if (!tab) throw 'janela sem aba'
  return tab
}

// A page that was open before the extension does not have its script yet.
const tell = async (tab, frame, message, ms = 1500) => {
  const send = () => chrome.tabs.sendMessage(tab, message, { frameId: frame })
  try {
    return await within(send(), ms)
  } catch (why) {
    if (!/Receiving end|Could not establish/.test(String(why?.message))) throw why
    await chrome.scripting.executeScript({ target: { tabId: tab, frameIds: [frame] }, files: ['pagina.js'], injectImmediately: true })
    return within(send(), ms)
  }
}

const ready = async tab => {
  // A new page: what is there may still be the old one.
  for (let turn = 0; turn < 60; turn++) {
    const now = await chrome.tabs.get(tab.id)
    if (now.status === 'complete') return now
    if (!now.pendingUrl && usable(now.url)) {
      try {
        const [state] = await chrome.scripting.executeScript({ target: { tabId: tab.id }, func: () => document.readyState, injectImmediately: true })
        if (state?.result && state.result !== 'loading') return now
      } catch { }
    }
    await new Promise(done => setTimeout(done, 25))
  }
  return chrome.tabs.get(tab.id)
}

const frames = async tab => {
  const list = await chrome.webNavigation.getAllFrames({ tabId: tab }) || []
  const plain = frame => {
    if (frame.errorOccurred) return false
    try { return !HUMAN.test(new URL(frame.url).hostname) && !/recaptcha/.test(frame.url) } catch { return true }
  }
  return list.filter(frame => frame.frameId === 0 || (frame.parentFrameId >= 0 && plain(frame))).slice(0, 12)
}

const read = async window => {
  let tab = await active(window)
  if (tab.status !== 'complete') tab = await ready(tab)
  if (!usable(tab.url)) throw 'página interna'
  const list = await frames(tab.id)
  const pages = await Promise.all(list.map(frame => tell(tab.id, frame.frameId, { op: 'ler' }, frame.frameId ? 500 : 1500).then(page => ({ ...page, frame: frame.frameId }), () => null)))
  const main = pages.find(page => page?.frame === 0)
  if (!main?.ok) throw 'não li a página'
  // Where each inner page is drawn: found by its size and address in the outer one.
  const inner = pages.filter(page => page?.ok && page.frame !== 0 && page.list.length)
  if (inner.length) {
    const [places] = await chrome.scripting.executeScript({ target: { tabId: tab.id }, func: () => [...document.querySelectorAll('iframe')].map(frame => { const r = frame.getBoundingClientRect(); return { src: frame.src, x: r.left + frame.clientLeft, y: r.top + frame.clientTop, w: frame.clientWidth, h: frame.clientHeight } }) }).catch(() => [{ result: [] }])
    for (const page of inner) {
      const fits = (places?.result || []).filter(place => Math.abs(place.w - page.w) < 3 && Math.abs(place.h - page.h) < 3)
      const place = fits.find(place => place.src === page.url) || fits[0]
      page.at = place ? [Math.round(place.x), Math.round(place.y)] : null
    }
  }
  return { tab: tab.id, url: tab.url, title: tab.title, pages: [main, ...inner] }
}

const act = async message => {
  const done = await tell(message.tab, message.frame, message.act, message.ms || 1800).catch(why => {
    // The click took the page away: that is what it had to do.
    if (/closed|removed|destroyed|back\/forward|No frame/i.test(String(why?.message))) return { ok: true, changed: true, gone: true }
    throw why
  })
  if (!done?.ok) throw done?.why || 'a página não respondeu'
  if (done.opens) {
    const from = await chrome.tabs.get(message.tab)
    await chrome.tabs.create({ url: done.opens, windowId: from.windowId, index: from.index + 1, openerTabId: from.id })
  }
  return done
}

const line = tab => ({ id: tab.id, title: tab.title, url: tab.url, active: tab.active })
// The answer already has a number of its own.
const after = tab => ({ tab: tab.id, title: tab.title })
const ACTS = {
  ola: () => ({ version: chrome.runtime.getManifest().version }),
  recarregar_extensao: () => { setTimeout(() => chrome.runtime.reload(), 100); return {} },
  janelas: async () => ({
    windows: (await chrome.windows.getAll({ populate: true, windowTypes: ['normal', 'popup', 'app'] })).map(one => ({ id: one.id, focused: one.focused, state: one.state, x: one.left, y: one.top, w: one.width, h: one.height, title: one.tabs?.find(tab => tab.active)?.title || '' })),
  }),
  ler: message => read(message.window),
  agir: act,
  texto: async message => {
    const tab = await ready(await active(message.window))
    if (!usable(tab.url)) throw 'página interna'
    const parts = await Promise.all((await frames(tab.id)).map(frame => tell(tab.id, frame.frameId, { op: 'texto' }, 1500).then(done => done.text, () => '')))
    return { url: tab.url, title: tab.title, text: parts.join('\n').slice(0, 60000) }
  },
  abas: async message => ({ tabs: (await chrome.tabs.query({ windowId: message.window })).map(line) }),
  ativar: async message => after(await chrome.tabs.update(message.tab, { active: true })),
  fechar: async message => { await chrome.tabs.remove(message.tabs); return {} },
  abrir: async message => after(await chrome.tabs.create({ url: message.url, windowId: message.window, active: true })),
  ir: async message => {
    const tab = await active(message.window)
    if (message.where === 'recarregar') await chrome.tabs.reload(tab.id)
    else if (message.where === 'voltar') {
      // The button of Chrome skips the pages where nobody touched the mouse, and the
      // history of the page does not.
      const back = usable(tab.url) && await chrome.scripting.executeScript({ target: { tabId: tab.id }, func: () => { const more = history.length > 1; history.back(); return more }, injectImmediately: true }).then(([done]) => done?.result, () => false)
      if (!back) await chrome.tabs.goBack(tab.id)
    }
    else if (message.where === 'avancar') await chrome.tabs.goForward(tab.id)
    else if (message.where === 'reabrir') await chrome.sessions.restore()
    else throw 'pedido desconhecido'
    return {}
  },
}

chrome.runtime.onStartup.addListener(connect)
chrome.runtime.onInstalled.addListener(connect)
// The background sleeps when nobody talks to it: this wakes it to look for the program.
chrome.alarms.create('ponte', { periodInMinutes: 0.5 })
chrome.alarms.onAlarm.addListener(connect)
connect()
