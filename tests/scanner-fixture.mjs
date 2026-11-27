// A protocol fixture, not a malware engine. Real signature updates need a ClamAV deployment check.
import net from 'node:net';
net.createServer(socket => {
  let buffer=Buffer.alloc(0), header=false, chunks=[], size=0;
  socket.setTimeout(30000,()=>socket.destroy());
  socket.on('data',chunk=>{
    buffer=Buffer.concat([buffer,chunk]);
    if(!header){if(buffer.length<10)return;if(buffer.subarray(0,10).toString()!=='zINSTREAM\0'){socket.destroy();return;}buffer=buffer.subarray(10);header=true;}
    while(buffer.length>=4){const n=buffer.readUInt32BE(0);if(n>65536){socket.destroy();return;}if(buffer.length<4+n)return;const data=buffer.subarray(4,4+n);buffer=buffer.subarray(4+n);if(n===0){const bytes=Buffer.concat(chunks);socket.end(bytes.includes('LUMA-SCANNER-TEST-BLOCK')?'stream: Fixture FOUND\0':bytes.includes('LUMA-SCANNER-TEST-ERROR')?'stream: fixture ERROR\0':'stream: OK\0');return;}size+=n;if(size>20971520){socket.destroy();return;}chunks.push(data);}
  });
  socket.on('error',()=>{});
}).listen(3310,'0.0.0.0');
