import subprocess,wave,time,re,unicodedata,os,random,struct
from piper import PiperVoice, SynthesisConfig
PT="""feche a aba|fecha essa aba|feche essa aba também|abra o youtube|abra o site da globo|role para baixo|role para cima|volte|volte na pesquisa|clique na seta de voltar|clique no segundo site|feche o pop-up|abra o programa gestão|traga o sistema de gestão para frente|abra o whatsapp|clique em enviar|pesquise por notícias de economia|pesquise no google por the news|abra a conversa com o renan|cole o link|copie o link da página|minimize tudo|atualize a página|abra uma nova aba|abra o chrome no perfil vértice|clique em caminhão agregado|vá em particulares|envie a mensagem|pare|continue|escreva uma resposta para essa mensagem mas não envie|abra o bloco de notas|feche a aba da amazon|aceite os cookies|próxima aba|abra a planilha de repasses|mostre as notas fiscais|clique em conferir serviços|abra o gmail|procure um notebook mais barato com dezesseis giga de memória""".split('|')
FREE='''ontem eu fui na praia com a minha irmã e choveu o dia inteiro|você viu o jogo do bahia ontem|preciso levar o carro na oficina amanhã cedo|o almoço ficou pronto pode vir comer|ele falou que chega depois das oito horas|a reunião foi remarcada para quinta feira|comprei pão leite e café no mercado|será que esse livro é bom você já leu|não esquece de pagar a conta de luz|vamos viajar para salvador no fim do ano'''.split('|')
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
for lang,voices,texts in (('pt',['pt_BR-faber-medium.onnx','pt_BR-cadu-medium.onnx'],PT),('en',['en_US-ryan-medium.onnx'],EN),('fr',['pt_BR-faber-medium.onnx','pt_BR-cadu-medium.onnx'],FREE)):
    for vi,v in enumerate(voices):
        voice=PiperVoice.load(v)
        for i,t in enumerate(texts):
            f=f'w/{lang}{vi}{i:02}.wav'
            with wave.open('x.wav','wb') as w: voice.synthesize_wav(t.capitalize()+'.',w,syn_config=SynthesisConfig(length_scale=0.85))
            subprocess.run(['sox','x.wav','-r','16000','-c','1','-b','16',f,'pad','0.4','0.4','gain','-14'],check=True)
            subprocess.run(['sox',f,'n.wav','synth','whitenoise','vol','0.012'],check=True); subprocess.run(['sox','-m','-v','1',f,'-v','1','n.wav','-b','16','y.wav'],check=True); os.replace('y.wav',f)
            items.append((lang,t,f))
def run(name,cmd):
    tot={'pt':[0,0,0,0],'en':[0,0,0,0],'fr':[0,0,0,0]}; miss=[]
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

words='renan vértice caminhão agregado particulares repasses the news'
base=open('tmpvoz/comandos.txt').read()+'='+words+'\n'; open('lista.txt','w').write(base)

os.environ.update(OSSK_LISTA='lista.txt',OSSK_INICIO='2',OSSK_PALAVRA='1.5',OSSK_MARGEM='0.001')
rows=[]
for l,t,f in items:
    p=subprocess.run(['b/bin/parakeet-cli','-m','ggml-parakeet-tdt-0.6b-v3-q4_k.bin','-f',f,'-t','3'],capture_output=True,text=True)
    o=[x for x in p.stderr.splitlines() if x.startswith('OSSK')]
    if not o: print('--',l,t,'sem segunda leitura:',p.stdout.strip()); rows.append((l,t,1e9,0,p.stdout,'')); continue
    h,free,cmd,_=o[0].split('|'); _,lost,whole=h.split(); rows.append((l,t,float(lost),int(whole),free,cmd))
    print(f'>> {l} {lost:>6} {whole} [{t}] livre:{free} comando:{cmd}')
for m in (0,2,4,6,8,10,12,15,20):
    r={}
    for l,t,lost,whole,free,cmd in rows:
        e,n=wer(t,cmd if whole and lost<=m else free); x=r.setdefault(l,[0,0,0,0]); x[0]+=e;x[1]+=n;x[2]+=e==0;x[3]+=1
    print('## margem',m,{k:f'WER {v[0]/v[1]:.1%} exatas {v[2]}/{v[3]}' for k,v in r.items()})
