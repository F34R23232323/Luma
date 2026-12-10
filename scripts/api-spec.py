#!/usr/bin/env python3
"""Generate the route/type inventory from Axum extractors; preserve contract notes.

Run after route or request type changes. This deliberately leaves serde_json::Value
open-ended; domain validation is documented separately and enforced by handlers.
"""
import json,re,pathlib,sys
ROOT=pathlib.Path(__file__).resolve().parent.parent
sources={p.stem:p.read_text() for p in (ROOT/'api/src').glob('*.rs')}
structs={}
for module,source in sources.items():
 for match in re.finditer(r'((?:#\[[^\n]+\]\s*)*)(?:pub\s+)?struct\s+(\w+)\s*\{([^{}]*)\}',source,re.S|re.M):
  structs[(module,match[2])]=(match[1],match[3])
def split(text):
 result=[];start=depth=0
 for n,c in enumerate(text):
  if c in '<([':depth+=1
  elif c in '>)]':depth-=1
  elif c==',' and depth==0:result.append(text[start:n]);start=n+1
 result.append(text[start:]);return result
schemas={}
def schema(typ,module):
 typ=typ.strip()
 if typ.startswith('Option<'):return {'anyOf':[schema(typ[7:-1],module),{'type':'null'}]}
 if typ.startswith('Vec<'):return {'type':'array','items':schema(typ[4:-1],module)}
 if typ.startswith(('HashMap<','BTreeMap<','Map<')):return {'type':'object','additionalProperties':schema(split(typ[typ.index('<')+1:-1])[1],module)}
 if typ in ['Value','serde_json::Value']:return {}
 if typ in ['RegisterPublicKeyCredential','PublicKeyCredential']:return {'type':'object','description':'WebAuthn browser credential serialized using the base64url contract in web/src/lib/passkeys.ts. Registration requires clientDataJSON and attestationObject; authentication requires authenticatorData and signature.'}
 if typ in ['String','str']:return {'type':'string'}
 if typ in ['Uuid','uuid::Uuid']:return {'type':'string','format':'uuid'}
 if 'DateTime<' in typ:return {'type':'string','format':'date-time'}
 if typ=='bool':return {'type':'boolean'}
 if re.fullmatch(r'[ui](8|16|32|64|128|size)',typ):return {'type':'integer',**({'minimum':0} if typ[0]=='u' else {})}
 if typ in ['f32','f64']:return {'type':'number'}
 parts=typ.split('::');name=parts[-1];m=parts[-2] if len(parts)>1 else module
 key=(m,name)
 if key not in structs:
  choices=[k for k in structs if k[1]==name]
  if len(choices)==1:key=choices[0]
  else:raise ValueError(f'Unresolved type {module}::{typ}: {choices}')
 m,name=key;ident=m+'_'+name
 if ident not in schemas:
  attrs,body=structs[key];out={'type':'object','properties':{}};schemas[ident]=out;required=[]
  if 'deny_unknown_fields' in attrs:out['additionalProperties']=False
  for field in split(re.sub(r'//[^\n]*','',body)):
   if not field.strip():continue
   if 'serde(skip)' in field or 'serde(skip_serializing)' in field:continue
   f=re.search(r'(?:pub\s+)?(\w+)\s*:\s*([^\n]+(?:\n\s*[^#\n]+)*)',re.sub(r'#\[[\s\S]*?\]','',field).strip())
   if not f:raise ValueError('Unparsed field '+ident+': '+field)
   fname,ftype=f[1],f[2].strip()
   rename=re.search(r'rename\s*=\s*"([^"]+)"',field)
   if rename:fname=rename[1]
   fschema=schema(ftype,m)
   if 'flatten' in field:
    flat=schemas[fschema['$ref'].split('/')[-1]];out['properties'].update(flat.get('properties',{}));required+=flat.get('required',[])
   else:
    out['properties'][fname]=fschema
    if not ftype.startswith('Option<') and 'default' not in field and 'serde(default' not in attrs:required.append(fname)
  if required:out['required']=required
 return {'$ref':'#/components/schemas/'+ident}
def extractor(signature,kind):
 match=re.search(r'\b'+kind+r'<',signature)
 if not match:return None
 start=match.end();depth=1
 for i in range(start,len(signature)):
  if signature[i]=='<':depth+=1
  elif signature[i]=='>':
   depth-=1
   if not depth:return signature[start:i]
 raise ValueError('Unclosed type')
notes={
 'files.upload':'Exactly one multipart file field. Signature-checked PDF/ZIP/audio/video up to 20 MiB or UTF-8 code/text up to 256 KiB, subject to instance limits. Private by default. Uses upload scope and upload role permission; counts against shared storage/upload quotas and scanner policy.',
 'files.list':'Owner-only paginated file inventory. page is zero-based; up to 50 files plus a more flag. Uses images:read scope and library permission.',
 'files.get':'Owner session/token or valid token query capability. Returns safe metadata only. Uses images:read for personal tokens. Disabled owners, expired and revoked capabilities return 404.',
 'files.content':'Authorized original bytes, including single HTTP byte ranges (206); no-store and nosniff. Text/code is text/plain; PDF/ZIP always use attachment disposition. Uses images:read scope for personal tokens. Reauthorizes every request, including ranges and HEAD.',
 'files.share':'Owner-only create/rotate link, 1–365 days. Uses shares:write scope and share permission. Returns URL with secret in fragment once; only its hash is stored. Replacing the link revokes the old link.',
 'files.revoke':'Owner-only capability revocation. Uses shares:write scope and share permission.',
 'files.remove':'Owner-only permanent deletion and link revocation. Storage is queued for existing garbage collection. Uses images:delete scope and library permission.',
 'media.list':'Lists owned images across folders by default. Set unfiled=true to include only images without a folder; folder selects one exact folder. Filters apply before pagination and totals.',
 'media.upload':'Multipart field file. Profile bearer tokens apply live server-side routing and cannot override it through query parameters. Profile H.264 MP4 recordings up to 30 seconds convert to GIF using options.video_gif (fast/balanced/detail/disabled); ready URLs include conversion_ms/ingest_ms/total_ms under timings. Session or personal upload tokens use image upload defaults. See docs/VIDEO.md for recording bounds and FFmpeg requirements.',
 'media.update':'Only the owner may change metadata. clear_folder removes membership; restore restores trash. Moderation blocks require a moderator to release.',
 'uploads.chunk':'Raw binary chunk, maximum 1 MiB. Upload-Offset must exactly match the persisted offset. Retry after checking the current session offset.',
 'uploads.start':'Reserve a bounded resumable upload. Keep the returned ID and fingerprint to resume; complete only after sending every byte.',
 'uploads.remote':'Fetch a public HTTP(S) image with DNS pinning, private-address rejection, bounded redirects and byte limits.',
 'uploads.archive':'Multipart file containing a ZIP. Bounded entry counts, expanded bytes and compression ratios; unsafe paths and encrypted archives are rejected. The result can contain per-entry errors.',
 'sharing.create':'Create a revocable capability. Return value contains its secret token once. Limits count admitted responses atomically; unlisted links are accessible to anyone possessing them.',
 'sharing.revoke':'Revocation takes effect before thumbnail, transformed and conditional-cache delivery authorization.',
 'reports.report':'Real delivery aggregates. Requests are not human views; unique counts are privacy-preserving viewer-day estimates. See docs/ANALYTICS.md for scopes and retention.',
 'integrations.create':'Encrypted endpoint URL and one-time HMAC signing secret. HTTPS/443, public DNS addresses, no redirects. Generic or Discord payloads; see docs/INTEGRATIONS.md.',
 'integrations.retry':'Requeue a failed or cancelled owned delivery with the same ID. The endpoint must be enabled and have pending queue capacity.',
 'auth.settings':'Merge user preferences, maximum 8 KiB. Includes appearance, saved layout and notifications; no instance policy changes.',
 'identity.save_policy':'Replaces the complete instance policy; omitted fields take their documented defaults. Read the current policy first. The replacement is validated and audited. Requires admin:settings. Operator file/environment ceilings still apply.',
 'identity.create_token':'Requires password confirmation. Returns the secret token once. Scopes are a subset of the creator’s permissions; expiration and rate limits remain enforced.',
 'lifecycle.export':'Owned account metadata, including integration history. Credentials, encryption material, URL capabilities and token hashes are excluded. Binaries use authenticated archive routes.',
 'operations.moderate':'Requires moderation permission and a reason. Blocking takes effect before every media/cache delivery path; records a durable audit event.',
 'auth.setup':'First account only, guarded by the operator setup secret. No default administrator password.',
}
paths={};inventory=[]
for match in re.finditer(r'\.route\("(/api/v1[^"]*)",(.*?)(?=\n?\s*\.route\(|\n\s*\.fallback\()',sources['main'],re.S):
 path=match[1][7:];chain=match[2]
 for method,module,handler in re.findall(r'\b(get|post|patch|put|delete)\((\w+)::(\w+)\)',chain):
  fm=re.search(r'pub async fn '+handler+r'\s*\((.*?)\)\s*->\s*([^\{]+)\{',sources[module],re.S)
  if not fm:raise ValueError('Missing handler '+module+'.'+handler)
  signature,returns=fm[1],fm[2];operation=module+'_'+handler
  label=handler.replace('_',' ').capitalize();tag=path.strip('/').split('/')[0]
  desc=notes.get(module+'.'+handler,'')
  admin=path.startswith('/admin');public=path.startswith('/public/') or path in ['/health','/auth/status','/auth/setup','/auth/login','/auth/register','/auth/reset','/auth/reset/request','/auth/verify','/auth/verify/request','/auth/oidc/start','/auth/oidc/callback','/auth/mfa/login','/auth/passkeys/login/start','/auth/passkeys/login/finish']
  desc+=(' Requires the applicable administrative permission; sensitive changes are audited.' if admin else '')
  desc+=(' Session mutations require a matching Origin header.' if method not in ['get'] and not public else '')
  op={'operationId':operation,'summary':label,'description':desc.strip(),'tags':[tag],'security':[] if public else [{'session':[]},{'personalToken':[]}], 'parameters':[], 'responses':{'200':{'description':'Successful response','content':{'application/json':{'schema':schema(extractor(returns,'Json') or 'Value',module)}}},'default':{'description':'Structured error; private resources may deliberately return 404. See API.md for status codes.','content':{'application/json':{'schema':{'$ref':'#/components/schemas/Error'}}}}}}
  if path.startswith(('/account','/auth','/settings','/admin','/notifications')) and not public:op['security']=[{'session':[]}]
  if path=='/upload':op['security'].append({'profileToken':[]})
  if module=='files' and handler in ['get','content']:op['security'].append({})
  for param in re.findall(r'\{(\w+)\}',path):op['parameters'].append({'name':param,'in':'path','required':True,'schema':{'type':'string'}})
  query=extractor(signature,'Query')
  if query:
   qs=schema(query,module);qs=schemas.get(qs.get('$ref','').split('/')[-1],qs)
   for name,value in qs.get('properties',{}).items():op['parameters'].append({'name':name,'in':'query','required':name in qs.get('required',[]),'schema':value})
  body=extractor(signature,'Json')
  if body:op['requestBody']={'required':True,'content':{'application/json':{'schema':schema(body,module)}}}
  if 'Multipart' in signature:op['requestBody']={'required':True,'content':{'multipart/form-data':{'schema':{'type':'object','required':['file'],'properties':{'file':{'type':'string','format':'binary'}}}}}}
  if module+'.'+handler=='uploads.chunk':
   op['parameters'].append({'name':'Upload-Offset','in':'header','required':True,'schema':{'type':'integer','minimum':0}})
   op['requestBody']={'required':True,'content':{'application/octet-stream':{'schema':{'type':'string','format':'binary'}}}}
  if path.endswith(('/archive','/preview','/qr','/content')):
   mime='application/zip' if path.endswith('/archive') else 'image/png' if path.endswith('/qr') else 'application/octet-stream'
   op['responses']['200']['content']={mime:{'schema':{'type':'string','format':'binary'}}}
  paths.setdefault(path,{})[method]=op;inventory.append((method,path,operation))
paths['/openapi.json']={'get':{'operationId':'openapi','summary':'OpenAPI document','tags':['documentation'],'security':[],'responses':{'200':{'description':'This OpenAPI 3.1 document'}}}}
schemas['Error']={'type':'object','required':['success','error'],'properties':{'success':{'const':False},'error':{'type':'string'}}}
spec={'openapi':'3.1.0','info':{'title':'Luma API','version':'1.0.0','description':'Complete registered API route and typed-input inventory. Domain rules and examples are in docs/API.md and the linked feature guides. JSON Value bodies/responses intentionally allow variable shapes. Session writes require the configured Origin. Personal token scopes are enforced separately from role permissions.'},'servers':[{'url':'/api/v1'}],'paths':paths,'components':{'securitySchemes':{'session':{'type':'apiKey','in':'cookie','name':'luma_session'},'personalToken':{'type':'http','scheme':'bearer','description':'Scoped personal API token; account/security/admin endpoints require a session.'},'profileToken':{'type':'http','scheme':'bearer','description':'Upload-only ShareX profile token.'}},'schemas':schemas}}
encoded=json.dumps(spec,indent=2)+'\n';target=ROOT/'api/openapi.json'
reference='# API route reference\n\nGenerated from registered Axum handlers and typed request extractors. See [API.md](API.md) for authentication, examples and feature-specific contracts. `/api-docs` provides an interactive explorer; `/api/v1/openapi.json` contains request/response schemas. JSON Value contracts intentionally remain open-ended.\n\n| Method | Route | Handler |\n| --- | --- | --- |\n'+''.join(f'| {method.upper()} | `/api/v1{path}` | `{operation}` |\n' for method,path,operation in sorted(inventory,key=lambda i:(i[1],i[0])))
if '--check' in sys.argv:
 if target.read_text()!=encoded:raise SystemExit('OpenAPI is stale: run python scripts/api-spec.py')
 if (ROOT/'docs/API-REFERENCE.md').read_text()!=reference:raise SystemExit('API reference is stale: run python scripts/api-spec.py')
else:target.write_text(encoded);(ROOT/'docs/API-REFERENCE.md').write_text(reference)
print(f'{sum(len(x) for x in paths.values())} operations; {len(schemas)} schemas')
