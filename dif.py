# python3 dif.py <antes> <depois>: quem melhorou e quem piorou, por tipo
import json,sys
A,B=sys.argv[1:3]
for e in ['limpo','jpg','zap','print','peq','gif']:
  try: v=json.load(open(f'saida/{B}-{e}/gabarito.json')); a={x['nome']:x for x in json.load(open(f'saida/{A}-{e}/gabarito.json'))}
  except FileNotFoundError: continue
  k='ruins' if e=='limpo' else 'real_ruins'; v=[x for x in v if x['nome'] in a and k in x and k in a[x['nome']]]
  pts=sum(x['pontos'] for x in v),sum(a[x['nome']]['pontos'] for x in v); r=sum(x[k] for x in v),sum(a[x['nome']][k] for x in v)
  d=sorted(v,key=lambda x:x[k]-a[x['nome']][k]); f=lambda L:[(x['nome'],a[x['nome']][k],x[k],a[x['nome']]['pontos'],x['pontos']) for x in L if x[k]!=a[x['nome']][k]]
  print(f"{e}: erro {r[1]}→{r[0]} · pontos {pts[1]}→{pts[0]}\n   + {f(d[:4])}\n   - {f(d[-4:])}")
