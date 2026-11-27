"""Library search, metadata privacy, image indexing and preferences on the isolated deployment."""
import io,json,secrets,time,unittest,urllib.parse
from PIL import Image,ImageDraw,ImageFont
from integration import Client,initialize,BASE
class Library(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
  if BASE!='http://localhost:18080':raise RuntimeError('Use the isolated test deployment.')
  cls.admin,_=initialize();cls.policy=cls.admin.request('/api/v1/admin/policy')[1]['policy'];cls.creds={'name':'Library fixture','email':f'library-{secrets.token_hex(6)}@example.test','password':secrets.token_urlsafe(30),'role':'user'}
  s,r,_=cls.admin.request('/api/v1/admin/users','POST',cls.creds);assert s==200,r;cls.owner=r['id'];cls.client=Client();assert cls.client.request('/api/v1/auth/login','POST',cls.creds)[0]==200
 @classmethod
 def tearDownClass(cls):
  cls.admin.request('/api/v1/admin/policy','PATCH',cls.policy);cls.client.request('/api/v1/account','DELETE',{'password':cls.creds['password'],'confirmation':cls.creds['email']})
 def call(self,path,method='GET',data=None,status=200):
  s,r,_=self.client.request(path,method,data);self.assertEqual(s,status,r);return r
 def upload(self,name,color=(220,40,40),size=(64,48),data=None,**options):
  if data is None:
   out=io.BytesIO();Image.new('RGB',size,color).save(out,'PNG');data=out.getvalue()
  self.call('/api/v1/uploads/defaults','PUT',options)
  s,r,_=self.client.upload(name=name,data=data,visibility=options.get('visibility','private'));self.assertEqual(s,200,r);return self.call('/api/v1/images/'+r['id'])
 def find(self,**query):return self.call('/api/v1/images?'+urllib.parse.urlencode(query))['images']
 def test_01_metadata_palette_filters_sort_and_saved_views(self):
  red=self.upload('red.png',filename_pattern='{id}');blue=self.upload('blue.png',(40,80,220),(128,64));duplicate=self.upload('blue-copy.png',(40,80,220),(128,64))
  self.call('/api/v1/images/'+red['id'],'PATCH',{'rating':5,'pinned':True,'tags':['work/design']});self.call('/api/v1/images/'+blue['id'],'PATCH',{'rating':1,'tags':['work/tools']})
  self.assertEqual(self.find(q='red.png')[0]['id'],red['id']);self.assertEqual(self.find(rating=4)[0]['id'],red['id']);self.assertEqual(len(self.find(min_width=100)),2);self.assertEqual(len(self.find(tag='work')),2)
  self.assertEqual({v['id'] for v in self.find(duplicates='true')},{blue['id'],duplicate['id']});self.assertEqual(self.find(color='#dc2828')[0]['id'],red['id']);self.assertEqual(self.find(after='2100-01-01'),[])
  self.call('/api/v1/images?after=not-a-date',status=400);self.call('/api/v1/images?min_width=-1',status=400);self.assertEqual(self.find(sort='dimensions')[0]['id'],red['id']) # Pins remain first in every sort.
  self.assertEqual(red['original_filename'],'red.png');self.assertEqual(red['metadata']['palette'],['#dc2828']);self.assertFalse(red['metadata']['alpha_channel'])
  saved=self.call('/api/v1/searches','POST',{'name':'Design favourites','query':{'tag':'work/design','rating':4},'layout':'large'});self.assertEqual(self.call('/api/v1/searches')[0]['query']['tag'],'work/design');self.assertFalse(any(v['id']==saved['id'] for v in self.admin.request('/api/v1/searches')[1]))
  self.call('/api/v1/searches/'+saved['id'],'DELETE')
  self.call('/api/v1/tags','POST',{'name':'work/design','color':'#aabbcc'});tags=self.call('/api/v1/tags');self.assertEqual(next(t['color'] for t in tags if t['name']=='work/design'),'#aabbcc')
  self.call('/api/v1/tags','POST',{'name':'work/creative','previous':'work/design','color':'#aabbcc'});self.assertEqual(self.find(tag='work/creative')[0]['id'],red['id'])
  self.assertEqual(next(t['count'] for t in self.call('/api/v1/tags') if t['name']=='work'),2)
  self.call('/api/v1/tags','POST',{'name':'projects','previous':'work','color':'#bbccdd'});self.assertEqual(len(self.find(tag='projects')),2);self.assertEqual(self.find(tag='work'),[])
  self.assertEqual(next(t['color'] for t in self.call('/api/v1/tags') if t['name']=='projects/creative'),'#aabbcc')
  self.call('/api/v1/tags','POST',{'name':'projects/sub','previous':'projects','color':'#bbccdd'},status=400)
  self.call('/api/v1/tags','DELETE',{'name':'projects'});self.assertEqual(self.find(tag='projects'),[])
 def test_02_exif_is_private_opt_in_and_orientation_is_baked_in(self):
  exif=Image.Exif();exif[271]='Test Camera';exif[272]='Fixture Model';exif[274]=6
  out=io.BytesIO();Image.new('RGB',(80,40),(50,150,90)).save(out,'JPEG',exif=exif)
  retained=self.upload('camera.jpg',data=out.getvalue(),retain_metadata=True,visibility='unlisted');self.assertEqual((retained['width'],retained['height']),(40,80));self.assertIn('Test Camera',retained['metadata']['exif']['Make'])
  s,body,h=self.client.request('/i/'+retained['id']+'.jpg',raw=True);self.assertEqual(s,200);self.assertEqual(len(Image.open(io.BytesIO(body)).getexif()),0)
  public=Client().request('/api/v1/public/'+retained['id'])[1];self.assertNotIn('metadata',public);self.assertNotIn('exif',public)
  removed=self.upload('camera-private.jpg',data=out.getvalue(),retain_metadata=False);self.assertEqual(removed['metadata']['exif'],{})
 def test_03_perceptual_similarity_and_avatar(self):
  def shape(color):
   out=io.BytesIO();im=Image.new('RGB',(64,64),color);ImageDraw.Draw(im).rectangle((0,0,31,63),fill='black');im.save(out,'PNG');return out.getvalue()
  one=self.upload('similar-one.png',data=shape((180,180,180)));two=self.upload('similar-two.png',data=shape((220,220,220)));ids={i['id'] for i in self.find(similar=one['id'],distance=0)};self.assertIn(one['id'],ids);self.assertIn(two['id'],ids)
  self.call('/api/v1/account/profile','PATCH',{'name':self.creds['name'],'username':None,'bio':'Profile fixture','avatar_image':one['id']});self.assertEqual(self.call('/api/v1/auth/me')['avatar_image'],one['id'])
  self.assertEqual(self.admin.request('/api/v1/account/profile','PATCH',{'name':'Admin','username':None,'bio':'','avatar_image':one['id']})[0],404)
 def test_04_independent_preferences_merge_without_losing_upload_defaults(self):
  self.call('/api/v1/uploads/defaults','PUT',{'tags':['persisted'],'quality':71});self.call('/api/v1/settings','PATCH',{'theme':'ocean'});self.call('/api/v1/settings','PATCH',{'recent_searches':['design']})
  me=self.call('/api/v1/auth/me');self.assertEqual(me['settings']['theme'],'ocean');self.assertEqual(me['settings']['uploads']['quality'],71);self.assertEqual(me['settings']['recent_searches'],['design'])
 def test_05_ocr_is_opt_in_local_and_searchable(self):
  self.assertFalse(self.policy['ocr'])
  im=Image.new('RGB',(1100,300),'white');draw=ImageDraw.Draw(im);font=ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf',70);draw.text((40,80),'LUMA SEARCHABLE ORCHID',fill='black',font=font);out=io.BytesIO();im.save(out,'PNG')
  uploaded=self.upload('text-fixture.png',data=out.getvalue());self.assertEqual(self.find(q='SEARCHABLE ORCHID'),[])
  s,r,_=self.admin.request('/api/v1/admin/policy','PATCH',{**self.policy,'ocr':True});self.assertEqual(s,200,r)
  found=[]
  for _ in range(120):
   found=self.find(q='SEARCHABLE ORCHID')
   if any(i['id']==uploaded['id'] for i in found):break
   time.sleep(1)
  self.assertTrue(any(i['id']==uploaded['id'] for i in found),'OCR job did not index the fixture text')
if __name__=='__main__':unittest.main(verbosity=2)
