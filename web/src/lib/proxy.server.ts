import { request as httpRequest } from 'node:http';
import { request as httpsRequest } from 'node:https';
import { Readable } from 'node:stream';
import type { ReadableStream as NodeReadableStream } from 'node:stream/web';

// Node fetch replaces Host with the target authority. A transparent reverse proxy
// must retain the original authority so the API can enforce delivery-host isolation.
export function proxy(request: Request, target: URL, clientAddress: string): Promise<Response> {
  return new Promise((resolve, reject) => {
    const headers: Record<string, string> = Object.fromEntries(request.headers);
    const connectionTokens = (headers.connection || '')
      .split(',')
      .map((v) => v.trim().toLowerCase());
    for (const name of [
      ...connectionTokens,
      'connection',
      'keep-alive',
      'proxy-authenticate',
      'proxy-authorization',
      'te',
      'trailer',
      'transfer-encoding',
      'upgrade',
      'expect'
    ])
      delete headers[name];
    // Even a malicious Connection: Host token must not change the authority.
    headers.host = request.headers.get('host') || '';
    // Append the actual connected peer; the API walks only configured trusted hops.
    const prior = request.headers.get('x-forwarded-for') || '';
    headers['x-forwarded-for'] =
      prior.length <= 900 && prior ? `${prior}, ${clientAddress}` : clientAddress;
    const send = target.protocol === 'https:' ? httpsRequest : httpRequest;
    const outgoing = send(target, { method: request.method, headers }, (incoming) => {
      const responseHeaders = new Headers();
      const drop = new Set([
        'connection',
        'keep-alive',
        'proxy-authenticate',
        'proxy-authorization',
        'te',
        'trailer',
        'transfer-encoding',
        'upgrade',
        ...(incoming.headers.connection || '').split(',').map((v) => v.trim().toLowerCase())
      ]);
      for (const [name, value] of Object.entries(incoming.headers)) {
        if (value === undefined || drop.has(name)) continue;
        for (const item of Array.isArray(value) ? value : [value])
          responseHeaders.append(name, item);
      }
      const status = incoming.statusCode || 502;
      if (request.method === 'HEAD' || [204, 205, 304].includes(status)) {
        incoming.resume();
        resolve(new Response(null, { status, headers: responseHeaders }));
      } else
        resolve(
          new Response(Readable.toWeb(incoming) as ReadableStream<Uint8Array>, {
            status,
            headers: responseHeaders
          })
        );
    });
    outgoing.setTimeout(60_000, () => outgoing.destroy(new Error('Upstream request timed out')));
    outgoing.once('error', reject);
    const abort = () => outgoing.destroy(new Error('Client disconnected'));
    if (request.signal.aborted) {
      abort();
      return;
    }
    request.signal.addEventListener('abort', abort, { once: true });
    outgoing.once('close', () => request.signal.removeEventListener('abort', abort));
    if (request.body && !['GET', 'HEAD'].includes(request.method)) {
      const body = Readable.fromWeb(request.body as NodeReadableStream<Uint8Array>);
      body.once('error', (error) => outgoing.destroy(error));
      outgoing.once('close', () => body.destroy());
      body.pipe(outgoing);
    } else outgoing.end();
  });
}
