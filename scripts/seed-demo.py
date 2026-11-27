"""Optional development seed. Imports real photographs through the upload API.
Never used by Docker startup. Credentials are random and saved only to .data.
"""
import sys,pathlib,json,secrets,urllib.request,concurrent.futures,time
ROOT=pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ROOT/'tests'))
from integration import Client

catalog=[
 ('Alpine stillness','photo-1464822759023-fed622ff2c3b',960,1200,'Landscapes',['mountains','nature'],'A quiet moment above the clouds. Sample photograph from Unsplash.'),
 ('Where the ocean breathes','photo-1518837695005-2083093ee35b',1000,700,'Landscapes',['ocean','blue'],'An open horizon and a little room to breathe. Sample photograph from Unsplash.'),
 ('The quieter path','photo-1441974231531-c6227db76b6e',960,1150,'Landscapes',['forest','green'],'Light finding its way through the trees. Sample photograph from Unsplash.'),
 ('A softer kind of morning','photo-1470071459604-3b5ec3a7fe05',1000,720,'Landscapes',['mist','nature'],'Layers of hills in the morning light. Sample photograph from Unsplash.'),
 ('Somewhere, a little slower','photo-1470770841072-f978cf4d019e',1000,750,'Personal',['travel','water'],'A still reflection at the edge of the day. Sample photograph from Unsplash.'),
 ('After the last light','photo-1519681393784-d120267933ba',960,1200,'Landscapes',['night','mountains'],'A mountain under a sky full of stars. Sample photograph from Unsplash.'),
 ('Room to grow','photo-1497250681960-ef046c08a56e',960,1000,'Design inspiration',['botanical','green'],'A study in natural shapes. Sample photograph from Unsplash.'),
 ('Golden hour, somewhere','photo-1500534623283-312aade485b7',1000,740,'Personal',['light','nature'],'Collecting a little late afternoon light. Sample photograph from Unsplash.'),
 ('Another point of view','photo-1501785888041-af3ef285b470',1000,750,'Personal',['travel','water'],'Looking out over still water. Sample photograph from Unsplash.'),
 ('The long way home','photo-1469474968028-56623f02e42e',960,1000,'Landscapes',['mountains','travel'],'A little perspective from the trail. Sample photograph from Unsplash.'),
 ('Nothing on the agenda','photo-1507525428034-b723cf961d3e',1000,700,'Personal',['beach','ocean'],'Sand, sea and an open afternoon. Sample photograph from Unsplash.'),
 ('A field of possibilities','photo-1472214103451-9374bd1c798e',1000,700,'Design inspiration',['green','nature'],'Finding inspiration in the everyday. Sample photograph from Unsplash.'),
]

def main():
 client=Client();creds_path=ROOT/'.data/dev-account.json'
 if creds_path.exists():creds=json.loads(creds_path.read_text())
 else:creds={'name':'Luma Studio','email':'studio@luma.local','password':secrets.token_urlsafe(32)}
 s,status,_=client.request('/api/v1/auth/status');assert s==200,status
 if not status['initialized']:
  s,r,_=client.request('/api/v1/auth/setup','POST',{**creds,'setup_token':(ROOT/'.data/setup-key').read_text().strip()});assert s==200,r
  creds_path.write_text(json.dumps(creds));creds_path.chmod(0o600)
 s,r,_=client.request('/api/v1/auth/login','POST',creds);assert s==200,r
 existing=client.request('/api/v1/collections')[1]
 if any(c['name']=='Sample library · Unsplash' for c in existing):print('Sample collection already exists; no additional imports.');return
 folders={}
 for name,color in [('Landscapes','#b7a1ff'),('Design inspiration','#dfb687'),('Screenshots','#90c7cb'),('Personal','#a7c799')]:
  s,f,_=client.request('/api/v1/folders','POST',{'name':name,'color':color});assert s==200,f;folders[name]=f['id']
 s,c,_=client.request('/api/v1/collections','POST',{'name':'Sample library · Unsplash','description':'Optional sample photographs imported through the real upload API. Photo URLs and credits are in docs/ASSETS.md.'});assert s==200,c
 cache=ROOT/'.data/sample-photos';cache.mkdir(exist_ok=True)
 def download(entry):
  title,id,w,h,*_=entry;path=cache/(id+'.jpg')
  if not path.exists():
   req=urllib.request.Request(f'https://images.unsplash.com/{id}?auto=format&fit=crop&w={w}&h={h}&q=88',headers={'User-Agent':'Luma-development-samples/0.1'})
   with urllib.request.urlopen(req,timeout=40) as r:path.write_bytes(r.read())
  return entry,path
 entries=list(concurrent.futures.ThreadPoolExecutor(max_workers=4).map(download,catalog))
 ids=[]
 for entry,path in reversed(entries):
  title,photo,w,h,folder,tags,desc=entry
  s,r,_=client.upload(name=title+'.jpg',data=path.read_bytes(),visibility='private',folder=folders[folder]);assert s==200,r;ids.append(r['id'])
  client.request('/api/v1/images/'+r['id'],'PATCH',{'description':desc,'tags':tags,'favorite':title in ['Alpine stillness','After the last light','Room to grow']})
 client.request('/api/v1/collections/'+c['id']+'/images','POST',{'image_ids':ids})
 s,p,_=client.request('/api/v1/profiles','POST',{'name':'Everyday screenshots','folder_id':folders['Screenshots'],'visibility':'unlisted','tags':['screenshot'],'date_routing':'none'});assert s==200,p
 sxcu=ROOT/'.data/everyday-screenshots.sxcu';sxcu.write_text(json.dumps(p['sxcu'],indent=2));sxcu.chmod(0o600)
 print(f'Imported {len(ids)} real sample images into the development workspace. Credentials and ShareX configuration are in the private .data directory.')

if __name__=='__main__':main()
