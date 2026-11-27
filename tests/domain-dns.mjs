// Isolated test fixture only: controlled TXT answers, including DNS-over-TCP fallback.
import dgram from 'node:dgram';
import net from 'node:net';
import http from 'node:http';
const records = new Map();
function response(query, tcp = false) {
  let offset = 12;
  const labels = [];
  while (query[offset]) { const n=query[offset++]; labels.push(query.subarray(offset,offset+n).toString()); offset+=n; }
  offset += 5;
  const row=records.get(labels.join('.').toLowerCase());
  const truncated=row?.tcp && !tcp;
  const values=truncated ? [] : row?.values || [];
  const header=Buffer.alloc(12);query.copy(header,0,0,2);header.writeUInt16BE(truncated ? 0x8380 : 0x8180,2);header.writeUInt16BE(1,4);header.writeUInt16BE(values.length,6);
  const answers=values.map(value=>{ const raw=Buffer.from(value);const answer=Buffer.alloc(13+raw.length);answer.writeUInt16BE(0xc00c,0);answer.writeUInt16BE(16,2);answer.writeUInt16BE(1,4);answer.writeUInt32BE(60,6);answer.writeUInt16BE(raw.length+1,10);answer[12]=raw.length;raw.copy(answer,13);return answer;});
  return Buffer.concat([header,query.subarray(12,offset),...answers]);
}
const udp=dgram.createSocket('udp4');udp.on('message',(query,peer)=>{try{udp.send(response(query),peer.port,peer.address);}catch{}});udp.bind(5300,'0.0.0.0');
net.createServer(socket=>{let buffered=Buffer.alloc(0);socket.on('data',chunk=>{buffered=Buffer.concat([buffered,chunk]);if(buffered.length<2||buffered.length<buffered.readUInt16BE(0)+2)return;try{const reply=response(buffered.subarray(2),true);const prefix=Buffer.alloc(2);prefix.writeUInt16BE(reply.length);socket.end(Buffer.concat([prefix,reply]));}catch{socket.destroy();}});}).listen(5300,'0.0.0.0');
http.createServer(async(req,res)=>{if(req.method==='POST'&&req.url==='/records'){try{let body='';for await(const chunk of req){body+=chunk;if(body.length>4096)throw Error();}const row=JSON.parse(body);if(typeof row.name!=='string'||!Array.isArray(row.values)||row.values.some(v=>typeof v!=='string'||Buffer.byteLength(v)>255))throw Error();records.set(row.name.toLowerCase(),row);res.writeHead(200,{'Content-Type':'application/json'});res.end('{"success":true}');}catch{res.writeHead(400);res.end();}}else{res.writeHead(404);res.end();}}).listen(5301,'0.0.0.0');
