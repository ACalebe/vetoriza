# python3 par.py <pasta antes> <pasta depois>: compara duas medições quaisquer em saida/
import json,sys
a,b=[{x['nome']:x for x in json.load(open(f'saida/{d}/gabarito.json')) if 'pontos' in x} for d in sys.argv[1:3]]
N=[n for n in a if n in b]; k='real_ruins' if a[N[0]].get('real_ruins') is not None else 'ruins'
print('aprovados',sum(a[n]['aprovado'] for n in N),'→',sum(b[n]['aprovado'] for n in N),'de',len(N))
for c in ('pontos',k): print(c,sum(a[n][c] for n in N),'→',sum(b[n][c] for n in N))
f=lambda L:[(n,a[n][c],b[n][c]) for n in L if a[n][c]!=b[n][c]]
for c in ('pontos',k):
  d=sorted(N,key=lambda n:b[n][c]-a[n][c]); print(f' {c} +',f(d[:7])); print(f' {c} -',f(d[-7:]))
