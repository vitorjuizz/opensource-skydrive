import subprocess,wave,time,re,unicodedata,os,random,struct
from piper import PiperVoice, SynthesisConfig
PT="""feche a aba|fecha essa aba|feche essa aba também|abra o youtube|abra o site da globo|role para baixo|role para cima|volte|volte na pesquisa|clique na seta de voltar|clique no segundo site|feche o pop-up|abra o programa gestão|traga o sistema de gestão para frente|abra o whatsapp|clique em enviar|pesquise por notícias de economia|pesquise no google por the news|abra a conversa com o renan|cole o link|copie o link da página|minimize tudo|atualize a página|abra uma nova aba|abra o chrome no perfil vértice|clique em caminhão agregado|vá em particulares|envie a mensagem|pare|continue|escreva uma resposta para essa mensagem mas não envie|abra o bloco de notas|feche a aba da amazon|aceite os cookies|próxima aba|abra a planilha de repasses|mostre as notas fiscais|clique em conferir serviços|abra o gmail|procure um notebook mais barato com dezesseis giga de memória""".split('|')
EN="""close the tab|open youtube|scroll down|go back|click on send|open a new tab|search for the news|click the second result|minimize everything|open the chat with john""".split('|')
def norm(t):
    t=unicodedata.normalize('NFD',t.lower()); t=''.join(c for c in t if unicodedata.category(c)!='Mn')
    return re.sub(r'[^a-z0-9 ]',' ',t.replace('-',' ')).split()
def wer(a,b):
    a,b=norm(a),norm(b); d=list(range(len(b)+1))
    for i,x in enumerate(a):
        p=d[0]; d[0]=i+1
        for j,y in enumerate(b): p,d[j+1]=d[j+1],min(p+(x!=y),d[j]+1,d[j+1]+1)
    return d[-1],len(a)
os.makedirs('w',exist_ok=True); items=[]
for lang,voices,texts in (('pt',['pt_BR-faber-medium.onnx','pt_BR-cadu-medium.onnx'],PT),('en',['en_US-ryan-medium.onnx'],EN)):
    for vi,v in enumerate(voices):
        voice=PiperVoice.load(v)
        for i,t in enumerate(texts):
            f=f'w/{lang}{vi}{i:02}.wav'
            with wave.open('x.wav','wb') as w: voice.synthesize_wav(t.capitalize()+'.',w,syn_config=SynthesisConfig(length_scale=0.85))
            subprocess.run(['sox','x.wav','-r','16000','-c','1','-b','16',f,'pad','0.4','0.4','gain','-14'],check=True)
            subprocess.run(['sox',f,'n.wav','synth','whitenoise','vol','0.012'],check=True); subprocess.run(['sox','-m','-v','1',f,'-v','1','n.wav','-b','16','y.wav'],check=True); os.replace('y.wav',f)
            items.append((lang,t,f))
def run(name,cmd):
    tot={'pt':[0,0,0,0],'en':[0,0,0,0]}; miss=[]
    t=time.time(); out=cmd([f for _,_,f in items]); el=time.time()-t
    for (l,txt,f),o in zip(items,out):
        e,n=wer(txt,o); r=tot[l]; r[0]+=e;r[1]+=n;r[2]+=e==0;r[3]+=1
        if e: miss.append(f'{txt} => {o}')
    print('##',name,{k:f'WER {v[0]/v[1]:.1%} exatas {v[2]}/{v[3]}' for k,v in tot.items()},f'{el/len(items)*1000:.0f} ms/frase'); print('\n'.join(miss[:60]),flush=True)
def cli(exe,model,extra):
    def go(files):
        r=[]
        for f in files:
            p=subprocess.run([exe,'-m',model,'-f',f,'-t','3']+extra,capture_output=True,text=True)
            r.append(' '.join(l for l in p.stdout.splitlines() if l.strip() and not l.startswith(('parakeet_','whisper_','Processed'))))
        return r
    return go
p=subprocess.run(['b/bin/parakeet-cli','-m','ggml-parakeet-tdt-0.6b-v3-q8_0.bin','-f',items[0][2],'-t','3'],capture_output=True,text=True); print(p.stdout[-600:],p.stderr[-2500:])
run('parakeet q8',cli('b/bin/parakeet-cli','ggml-parakeet-tdt-0.6b-v3-q8_0.bin',[]))
run('parakeet q4_k',cli('b/bin/parakeet-cli','ggml-parakeet-tdt-0.6b-v3-q4_k.bin',[]))
run('whisper small',cli('b/bin/whisper-cli','ggml-small-q5_1.bin',['-nt','-l','auto','-np']))
