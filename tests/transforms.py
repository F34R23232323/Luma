"""Pixel, animation and validation checks for the real isolated image processor."""
import io, secrets, unittest, urllib.parse
from PIL import Image, ImageDraw
from integration import Client, initialize, BASE

class Transforms(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
  if BASE != 'http://localhost:18080':raise RuntimeError('Use isolated deployment.')
  cls.admin,_=initialize();cls.creds={'name':'Transform fixture','email':f'transform-{secrets.token_hex(6)}@example.test','password':secrets.token_urlsafe(30),'role':'user'}
  s,r,_=cls.admin.request('/api/v1/admin/users','POST',cls.creds);assert s==200,r;cls.client=Client();assert cls.client.request('/api/v1/auth/login','POST',cls.creds)[0]==200
 @classmethod
 def tearDownClass(cls):assert cls.client.request('/api/v1/account','DELETE',{'password':cls.creds['password'],'confirmation':cls.creds['email']})[0]==200
 def upload(self,im=None,data=None,name='effects.png'):
  if data is None:
   f=io.BytesIO();(im or Image.new('RGB',(96,64),(40,80,120))).save(f,'PNG');data=f.getvalue()
  s,r,_=self.client.upload(name=name,data=data);self.assertEqual(s,200,r);return r
 def transformed(self,im,ext='png',**query):
  path=f'/i/{im["id"]}.{ext}?'+urllib.parse.urlencode(query);s,b,h=self.client.request(path,raw=True);self.assertEqual(s,200,b[:250]);return Image.open(io.BytesIO(b)),b,h
 def test_01_geometry_padding_background_rounding_and_original(self):
  source=Image.new('RGBA',(96,64),(40,80,120,255));ImageDraw.Draw(source).rectangle((0,0,47,31),fill=(220,30,20,255));im=self.upload(source);original=self.client.request('/i/'+im['id']+'.png',raw=True)[1]
  result,_,_=self.transformed(im,crop='0,0,48,32',scale=50,rotate=90,flip='both',padding=4,background='00ff00');self.assertEqual(result.size,(24,32));self.assertEqual(result.convert('RGB').getpixel((0,0)),(0,255,0));self.assertEqual(result.convert('RGB').getpixel((12,16)),(220,30,20))
  result,_,_=self.transformed(im,w=80,h=80,fit='pad',background='ff0000');self.assertEqual(result.size,(80,80));self.assertEqual(result.convert('RGB').getpixel((40,0)),(255,0,0))
  result,_,_=self.transformed(im,round=20);self.assertEqual(result.convert('RGBA').getpixel((0,0))[3],0);self.assertEqual(result.convert('RGBA').getpixel((48,32))[3],255)
  result,_,_=self.transformed(im,round=20,background='ffffff',ext='jpg');self.assertTrue(min(result.convert('RGB').getpixel((0,0)))>230)
  self.assertEqual(self.client.request('/i/'+im['id']+'.png',raw=True)[1],original)
 def test_02_colour_effects_watermark_and_pixelation(self):
  im=self.upload();result,_,_=self.transformed(im,exposure=1);self.assertEqual(result.getpixel((40,30))[:3],(80,160,240))
  result,_,_=self.transformed(im,saturation=-100);p=result.getpixel((40,30));self.assertEqual(p[0],p[1]);self.assertEqual(p[1],p[2])
  result,_,_=self.transformed(im,temperature=80);self.assertEqual(result.getpixel((40,30))[:3],(60,80,100))
  result,_,_=self.transformed(im,vignette=80);self.assertLess(result.getpixel((0,0))[0],result.getpixel((48,32))[0])
  result,_,_=self.transformed(im,watermark='LUMA',watermark_color='ffffff');self.assertEqual(result.getpixel((0,0))[:3],(40,80,120));self.assertTrue(any(p[0]>200 for p in result.get_flattened_data()))
  source=Image.new('RGB',(96,64));source.putdata([(x*2,y*3,90) for y in range(64) for x in range(96)]);im=self.upload(source);result,_,_=self.transformed(im,pixelate=16,sharpen=1);self.assertEqual(result.getpixel((1,1)),result.getpixel((10,10)));self.assertNotEqual(result.getpixel((1,1)),result.getpixel((50,50)))
 def test_03_animation_preserves_frames_timing_and_transforms_gif_apng_webp(self):
  frames=[Image.new('RGBA',(40,30),'red'),Image.new('RGBA',(40,30),'blue')]
  for format,extension in [('GIF','gif'),('PNG','png'),('WEBP','webp')]:
   f=io.BytesIO();frames[0].save(f,format,save_all=True,append_images=frames[1:],duration=[100,200],loop=2,lossless=True);im=self.upload(data=f.getvalue(),name='animation.'+extension);self.assertEqual(im['width'],40)
   original,_,_=self.transformed(im,ext='png');self.assertEqual(original.n_frames,2)
   for output in ['gif','png']:
    result,_,h=self.transformed(im,ext=output,w=20,filter='noir');self.assertEqual(result.n_frames,2);self.assertEqual(result.size,(20,15));self.assertEqual(h['Content-Type'],'image/'+output)
    pixels=[]
    for i,delay in enumerate([100,200]):result.seek(i);self.assertAlmostEqual(result.info['duration'],delay,delta=1);p=result.convert('RGB').getpixel((10,7));self.assertLessEqual(abs(p[0]-p[1]),2);pixels.append(p)
    self.assertNotEqual(*pixels)
   self.assertEqual(self.client.request(f'/i/{im["id"]}.jpg?w=20')[0],400)
 def test_04_dithered_gif_is_real_transparent_and_static(self):
  source=Image.new('RGBA',(96,64),(0,0,0,0));draw=ImageDraw.Draw(source)
  for x in range(10,86):draw.line((x,10,x,53),fill=(x*2,x*2,x*2,255))
  im=self.upload(source);result,b,h=self.transformed(im,ext='gif',dither='true',discord='true');self.assertTrue(b.startswith(b'GIF'));self.assertEqual(h['Content-Type'],'image/gif');self.assertEqual(result.n_frames,2);self.assertEqual(result.convert('RGBA').getpixel((0,0))[3],0);first=result.convert('RGBA').tobytes();result.seek(1);self.assertEqual(first,result.convert('RGBA').tobytes())
 def test_05_invalid_effects_and_unsafe_formats_rejected_and_normalized_etags(self):
  im=self.upload()
  for query in [{'crop':'0,0,0,10'},{'crop':'90,0,30,10'},{'scale':0},{'scale':10,'w':20},{'padding':1025},{'exposure':'NaN'},{'background':'oops'},{'watermark':'\nunsafe'},{'round':9000},{'w':8192,'h':8192},{'pixelate':129}]:
   self.assertEqual(self.client.request(f'/i/{im["id"]}.png?'+urllib.parse.urlencode(query))[0],400,query)
  _,_,plain=self.transformed(im,w=40);_,_,normalized=self.transformed(im,w=40,filter='original',brightness=0,contrast=0,rotate=0,fit='contain',dither='false');self.assertEqual(plain['ETag'],normalized['ETag'])
  for name,data in [('script.svg',b'<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>'),('invalid.avif',b'\x00\x00\x00\x18ftypavif\x00\x00\x00\x00avifmif1'),('invalid.heic',b'\x00\x00\x00\x18ftypheic\x00\x00\x00\x00heicmif1')]:self.assertIn(self.client.upload(name=name,data=data)[0],[400,415])

if __name__=='__main__':unittest.main(verbosity=2)
