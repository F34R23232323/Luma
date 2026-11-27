"""Account security tests. Only run on the isolated luma-test project."""
import base64, hashlib, hmac, json, os, re, secrets, struct, subprocess, time, unittest
from integration import Client, initialize, ROOT

def totp(secret, step=None):
    key=base64.b32decode(secret+'='*((8-len(secret)%8)%8))
    data=hmac.new(key,struct.pack('>Q',int(time.time())//30 if step is None else step),hashlib.sha1).digest()
    offset=data[-1]&15
    return f'{(struct.unpack(">I",data[offset:offset+4])[0]&0x7fffffff)%1000000:06d}'

class Accounts(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if os.environ.get('TEST_API_URL')!='http://localhost:18080':
            raise RuntimeError('Account tests require the isolated API at localhost:18080.')
        # Reset only registration counters in the explicitly isolated deployment.
        # Repeated regression runs must not inherit another run's hourly budget.
        subprocess.run(['docker','compose','-p','luma-test','-f','compose.yaml','-f','compose.test.yaml','exec','-T','redis','redis-cli','EVAL','for _,k in ipairs(redis.call("KEYS","register:*")) do redis.call("DEL",k) end; return 1','0'],cwd=ROOT,check=True,capture_output=True)
        cls.admin,cls.admin_creds=initialize();cls.policy=cls.admin.request('/api/v1/admin/policy')[1]['policy'];cls.users=[]
    def member(self):
        credentials={'name':'Security fixture','email':f'security-{secrets.token_hex(6)}@example.test','password':secrets.token_urlsafe(24),'role':'user'}
        s,data,_=self.admin.request('/api/v1/admin/users','POST',credentials);self.assertEqual(s,200,data)
        client=Client();self.assertEqual(client.request('/api/v1/auth/login','POST',credentials)[0],200)
        self.users.append((data['id'],credentials,client));return data['id'],credentials,client
    def policy_update(self,**fields):
        policy=self.admin.request('/api/v1/admin/policy')[1]['policy'];policy.update(fields)
        s,result,_=self.admin.request('/api/v1/admin/policy','PATCH',policy);self.assertEqual(s,200,result)
    def mail_token(self,email,kind):
        # Only an explicit file-delivery test worker is used. No SMTP or external recipient.
        for _ in range(20):
            result=subprocess.run(['docker','compose','-p','luma-test','-f','compose.yaml','-f','compose.test.yaml','exec','-T','worker','sh','-c','for f in /data/mail/*.json; do [ -f "$f" ] && cat "$f" && printf "\\n"; done'],cwd=ROOT,capture_output=True,text=True)
            for line in result.stdout.splitlines():
                try:mail=json.loads(line)
                except ValueError:continue
                if mail.get('to')==email and f'/account/{kind}#' in mail.get('body',''):
                    return re.search(r'#token=([a-f0-9]{64})',mail['body'])[1]
            time.sleep(.5)
        self.fail('Test mail was not delivered by the worker')
    def test_01_totp_challenge_replay_recovery_and_disable(self):
        id,creds,owner=self.member()
        s,enrollment,_=owner.request('/api/v1/auth/mfa/begin','POST',{'password':creds['password']});self.assertEqual(s,200,enrollment)
        self.assertTrue(enrollment['uri'].startswith('otpauth://totp/'))
        previous=int(time.time())//30-1
        s,result,_=owner.request('/api/v1/auth/mfa/confirm','POST',{'code':totp(enrollment['secret'],previous)});self.assertEqual(s,200,result)
        codes=result['recovery_codes'];self.assertEqual(len(codes),10)
        visitor=Client();s,challenge,h=visitor.request('/api/v1/auth/login','POST',creds);self.assertEqual(s,200);self.assertTrue(challenge['mfa_required']);self.assertNotIn('Set-Cookie',h)
        self.assertEqual(visitor.request('/api/v1/images')[0],401)
        self.assertEqual(visitor.request('/api/v1/auth/mfa/login','POST',{'challenge':challenge['challenge'],'code':'incorrect'})[0],401)
        s,data,_=visitor.request('/api/v1/auth/mfa/login','POST',{'challenge':challenge['challenge'],'code':totp(enrollment['secret'])});self.assertEqual(s,200,data)
        self.assertEqual(visitor.request('/api/v1/auth/mfa/login','POST',{'challenge':challenge['challenge'],'code':totp(enrollment['secret'])})[0],401)
        second=Client();challenge=second.request('/api/v1/auth/login','POST',creds)[1]
        self.assertEqual(second.request('/api/v1/auth/mfa/login','POST',{'challenge':challenge['challenge'],'code':codes[0]})[0],200)
        third=Client();challenge=third.request('/api/v1/auth/login','POST',creds)[1]
        self.assertEqual(third.request('/api/v1/auth/mfa/login','POST',{'challenge':challenge['challenge'],'code':codes[0]})[0],401)
        self.assertEqual(owner.request('/api/v1/auth/mfa','DELETE',{'password':creds['password'],'code':codes[1]})[0],200)
        self.assertFalse(owner.request('/api/v1/auth/mfa')[1]['enabled'])
    def test_02_scoped_api_tokens_owner_checks_rate_and_revocation(self):
        _,creds,owner=self.member()
        s,data,_=owner.request('/api/v1/account/tokens','POST',{'name':'Read fixture','password':creds['password'],'scopes':['images:read'],'expires_days':1,'rate_limit':2});self.assertEqual(s,200,data)
        token=data['token'];headers={'Authorization':'Bearer '+token,'Origin':None};visitor=Client()
        self.assertEqual(visitor.request('/api/v1/images',headers=headers)[0],200)
        self.assertEqual(visitor.request('/api/v1/folders',headers=headers)[0],403)
        self.assertEqual(visitor.request('/api/v1/admin',headers=headers)[0],403)
        self.assertEqual(visitor.upload(token=token)[0],403)
        self.assertEqual(visitor.request('/api/v1/images',headers=headers)[0],200)
        self.assertEqual(visitor.request('/api/v1/images',headers=headers)[0],429)
        self.assertNotIn(token,json.dumps(owner.request('/api/v1/account/tokens')[1]))
        self.assertEqual(owner.request('/api/v1/account/tokens/'+data['id'],'DELETE')[0],200)
        self.assertEqual(visitor.request('/api/v1/images',headers=headers)[0],401)
        s,upload,_=owner.request('/api/v1/account/tokens','POST',{'name':'Upload fixture','password':creds['password'],'scopes':['upload','images:read'],'expires_days':1,'rate_limit':20});self.assertEqual(s,200)
        s,media,_=visitor.upload(token=upload['token']);self.assertEqual(s,200,media)
        self.assertEqual(owner.request('/api/v1/images/'+media['id'])[1]['source'],'API')
    def test_03_registration_verification_and_approval(self):
        self.policy_update(registration='approval',email_verification=True)
        creds={'name':'Registration fixture','email':f'verify-{secrets.token_hex(6)}@example.test','password':secrets.token_urlsafe(24),'username':'verify-'+secrets.token_hex(4)};visitor=Client()
        s,result,_=visitor.request('/api/v1/auth/register','POST',creds);self.assertEqual(s,200,result);self.assertTrue(result['approval_required']);self.assertTrue(result['email_verification_required'])
        self.assertEqual(visitor.request('/api/v1/auth/login','POST',creds)[0],403)
        token=self.mail_token(creds['email'],'verify');self.assertEqual(visitor.request('/api/v1/auth/verify','POST',{'token':token})[0],200);self.assertEqual(visitor.request('/api/v1/auth/verify','POST',{'token':token})[0],400)
        self.assertEqual(visitor.request('/api/v1/auth/login','POST',creds)[0],403)
        rows=self.admin.request('/api/v1/admin')[1]['users'];id=next(u['id'] for u in rows if u['email']==creds['email']);self.users.append((id,creds,visitor))
        self.assertEqual(self.admin.request('/api/v1/admin/users/'+id,'PATCH',{'approved':True})[0],200)
        self.assertEqual(visitor.request('/api/v1/auth/login','POST',{**creds,'email':creds['username']})[0],200)
    def test_04_password_recovery_revokes_existing_sessions(self):
        _,creds,owner=self.member();visitor=Client()
        self.assertEqual(visitor.request('/api/v1/auth/reset/request','POST',{'email':creds['email']})[0],200)
        token=self.mail_token(creds['email'],'reset');new=secrets.token_urlsafe(24)
        self.assertEqual(visitor.request('/api/v1/auth/reset','POST',{'token':token,'password':new})[0],200)
        self.assertEqual(owner.request('/api/v1/auth/me')[0],401)
        self.assertEqual(visitor.request('/api/v1/auth/reset','POST',{'token':token,'password':new})[0],400)
        self.assertEqual(visitor.request('/api/v1/auth/login','POST',creds)[0],401)
        creds['password']=new;self.assertEqual(visitor.request('/api/v1/auth/login','POST',creds)[0],200)
    def test_05_invitation_binding_single_use_and_roles(self):
        self.policy_update(registration='invitation',email_verification=False)
        creds={'name':'Invited fixture','email':f'invite-{secrets.token_hex(6)}@example.test','password':secrets.token_urlsafe(24)};visitor=Client()
        self.assertEqual(visitor.request('/api/v1/auth/register','POST',creds)[0],400)
        s,invite,_=self.admin.request('/api/v1/admin/invitations','POST',{'email':creds['email'],'role':'user','days':1});self.assertEqual(s,200)
        raw=invite['url'].split('#invitation=')[1]
        self.assertEqual(visitor.request('/api/v1/auth/register','POST',{**creds,'email':'wrong@example.test','invitation':raw})[0],400)
        self.assertEqual(visitor.request('/api/v1/auth/register','POST',{**creds,'invitation':raw})[0],200)
        self.assertEqual(visitor.request('/api/v1/auth/register','POST',{**creds,'invitation':raw})[0],400)
        self.assertEqual(visitor.request('/api/v1/auth/login','POST',creds)[0],200)
        id=visitor.request('/api/v1/auth/me')[1]['id'];self.users.append((id,creds,visitor))
        role='restricted-'+secrets.token_hex(4);self.assertEqual(self.admin.request('/api/v1/admin/roles','POST',{'name':role,'permissions':['library']})[0],200)
        self.assertEqual(self.admin.request('/api/v1/admin/users/'+id,'PATCH',{'role':role})[0],200)
        self.assertEqual(visitor.request('/api/v1/auth/me')[0],401)
        self.assertEqual(visitor.request('/api/v1/auth/login','POST',creds)[0],200)
        self.assertEqual(visitor.request('/api/v1/images')[0],200);self.assertEqual(visitor.upload()[0],403);self.assertEqual(visitor.request('/api/v1/admin/roles')[0],403)
    def test_06_export_and_account_deletion(self):
        id,creds,owner=self.member();s,media,_=owner.upload(visibility='unlisted');self.assertEqual(s,200)
        folder=owner.request('/api/v1/folders','POST',{'name':'Delete fixture'})[1]['id']
        owner.request('/api/v1/profiles','POST',{'name':'Delete profile','folder_id':folder,'visibility':'unlisted','tags':[],'date_routing':'none'})
        exported=owner.request('/api/v1/account/export')[1];self.assertEqual(exported['account']['id'],id);self.assertNotIn('storage_key',json.dumps(exported));self.assertNotIn('password_hash',json.dumps(exported));self.assertNotIn('token_hash',json.dumps(exported));self.assertEqual(exported['version'],2);self.assertEqual(len(exported['records']['profiles']),1);self.assertTrue(exported['records']['login_history']);self.assertIn('albums',exported['records'])
        s,data,_=owner.request('/api/v1/account','DELETE',{'password':creds['password'],'confirmation':creds['email']});self.assertEqual(s,200,data)
        self.assertEqual(owner.request('/api/v1/auth/me')[0],401);self.assertEqual(Client().request('/i/'+media['id']+'.png',raw=True)[0],404)
    @classmethod
    def tearDownClass(cls):
        cls.admin.request('/api/v1/admin/policy','PATCH',cls.policy)
        for id,creds,client in cls.users:
            cls.admin.request('/api/v1/admin/users/'+id,'PATCH',{'disabled':True})

if __name__=='__main__':unittest.main(verbosity=2)
