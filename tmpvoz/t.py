import json,time,wave,glob,sys
from vosk import Model,KaldiRecognizer
m=Model('vosk-model-small-pt-0.3')
v="""abra abre abrir feche fecha fechar clique clica role rola desça desce suba sobe uol g1 globo youtube google gmail whatsapp chrome instagram facebook netflix claude chatgpt gemini shopee amazon spotify bloco notas calculadora configurações aba guia próxima anterior nova volta voltar avança atualize atualiza página recarregue recarrega minimize minimiza maximize maximiza janela tudo para pare parar área de trabalho tela print volume aumente aumenta diminua diminui mudo pausa continue música vídeo primeiro segundo resultado downloads explorador arquivos word excel max essa esta isso site""".split()
print('MISSING',[w for w in v if m.vosk_model_find_word(w)<0])
cmds=["abra o bloco de notas","abre o bloco de notas","clique em arquivo","para tudo","feche a aba","próxima aba","role para baixo","abra o youtube","abra o google","minimize tudo","volte","atualize a página"]
for g in (None,cmds):
  for f in ['abrir','clicar','parar','longo','ruido','conversa']:
    w=wave.open(f'experimental/assistente/testes/{f}.wav'); 
    r=KaldiRecognizer(m,w.getframerate(),json.dumps(g+['[unk]'])) if g else KaldiRecognizer(m,w.getframerate())
    r.SetWords(True); last='';cpu=time.time();t=0
    print('==',f,'gram' if g else 'free',w.getnframes()/w.getframerate())
    while True:
      d=w.readframes(w.getframerate()//10)
      if not d: break
      t+=.1
      if r.AcceptWaveform(d): x=json.loads(r.Result()); print('  %.1f FINAL'%t,x.get('text'),[(q['word'],round(q['end'],2),round(q['conf'],2)) for q in x.get('result',[])])
      else:
        p=json.loads(r.PartialResult())['partial']
        if p!=last: print('  %.1f'%t,p); last=p
    x=json.loads(r.FinalResult()); print('  end',x.get('text'),[(q['word'],round(q['end'],2),round(q['conf'],2)) for q in x.get('result',[])],'cpu %.2f'%(time.time()-cpu))
