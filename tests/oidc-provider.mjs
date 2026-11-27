// Isolated integration-test identity provider. Never include in the production stack.
import http from 'node:http';
import crypto from 'node:crypto';
const issuer='http://oidc:13003';
const {privateKey,publicKey}=crypto.generateKeyPairSync('rsa',{modulusLength:2048});
const jwk={...publicKey.export({format:'jwk'}),kid:'test-key',use:'sig',alg:'RS256'};
const codes=new Map();
const b64=v=>Buffer.from(typeof v==='string'?v:JSON.stringify(v)).toString('base64url');
const escape=v=>String(v).replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
function json(res,status,data){res.writeHead(status,{'Content-Type':'application/json','Cache-Control':'no-store'});res.end(JSON.stringify(data));}
http.createServer(async(req,res)=>{
 const url=new URL(req.url,issuer);
 if(url.pathname==='/.well-known/openid-configuration')return json(res,200,{issuer,authorization_endpoint:issuer+'/authorize',token_endpoint:issuer+'/token',jwks_uri:issuer+'/keys',response_types_supported:['code'],subject_types_supported:['public'],id_token_signing_alg_values_supported:['RS256'],token_endpoint_auth_methods_supported:['client_secret_basic'],code_challenge_methods_supported:['S256'],scopes_supported:['openid','profile','email']});
 if(url.pathname==='/keys')return json(res,200,{keys:[jwk]});
 if(url.pathname==='/authorize'){
  const redirect=url.searchParams.get('redirect_uri');
  if(redirect!=='http://localhost:13001/api/v1/auth/oidc/callback'||url.searchParams.get('client_id')!=='luma-tests'||url.searchParams.get('code_challenge_method')!=='S256')return json(res,400,{error:'invalid_request'});
  if(!url.searchParams.has('approve')){
   res.writeHead(200,{'Content-Type':'text/html','Cache-Control':'no-store'});
   const fields=[...url.searchParams].map(([k,v])=>`<input type="hidden" name="${escape(k)}" value="${escape(v)}">`).join('');
   return res.end(`<title>Isolated OIDC fixture</title><form>${fields}<h1>Test identity provider</h1><label>Email <input name="email" type="email" required></label><label>Subject <input name="subject" required></label><label>Response <select name="mode"><option value="valid">Valid</option><option value="bad-nonce">Invalid nonce</option></select></label><button name="approve" value="yes">Authorize test identity</button></form>`);
  }
  const code=crypto.randomBytes(24).toString('hex');codes.set(code,{...Object.fromEntries(url.searchParams),expires:Date.now()+60000});
  const target=new URL(redirect);target.searchParams.set('state',url.searchParams.get('state'));target.searchParams.set('code',code);
  res.writeHead(302,{Location:target.toString(),'Cache-Control':'no-store'});return res.end();
 }
 if(url.pathname==='/token'&&req.method==='POST'){
  let body='';for await(const chunk of req){body+=chunk;if(body.length>16384)return json(res,413,{error:'invalid_request'});}
  if(req.headers.authorization!=='Basic '+Buffer.from('luma-tests:test-secret-for-isolated-provider').toString('base64'))return json(res,401,{error:'invalid_client'});
  const form=new URLSearchParams(body);const code=form.get('code');const data=codes.get(code);codes.delete(code);
  if(!data||data.expires<Date.now()||form.get('redirect_uri')!==data.redirect_uri||crypto.createHash('sha256').update(form.get('code_verifier')||'').digest('base64url')!==data.code_challenge)return json(res,400,{error:'invalid_grant'});
  const access=crypto.randomBytes(24).toString('hex'),now=Math.floor(Date.now()/1000);
  const claims={iss:issuer,sub:data.subject,email:data.email,email_verified:true,name:'OIDC fixture',aud:'luma-tests',iat:now,exp:now+300,nonce:data.mode==='bad-nonce'?'invalid':data.nonce,at_hash:crypto.createHash('sha256').update(access).digest().subarray(0,16).toString('base64url')};
  const signed=b64({alg:'RS256',kid:'test-key',typ:'JWT'})+'.'+b64(claims);
  return json(res,200,{access_token:access,token_type:'Bearer',expires_in:300,id_token:signed+'.'+crypto.sign('RSA-SHA256',Buffer.from(signed),privateKey).toString('base64url')});
 }
 json(res,404,{error:'not_found'});
}).listen(13003,'0.0.0.0');
