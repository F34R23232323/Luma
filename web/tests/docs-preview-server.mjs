import { createServer } from 'node:http';
import { readFileSync } from 'node:fs';
import { responseFor } from './preview-data.mjs';
createServer((request, response) => {
  const url = new URL(request.url || '/', 'http://127.0.0.1:18081');
  const data =
    url.pathname === '/api/v1/openapi.json'
      ? JSON.parse(readFileSync('../api/openapi.json', 'utf8'))
      : responseFor(url.pathname.replace('/api/v1', ''), url.searchParams);
  response.setHeader('Content-Type', 'application/json');
  response.statusCode = data === undefined ? 404 : 200;
  response.end(JSON.stringify(data ?? { error: 'Unknown documentation fixture' }));
}).listen(18081, '127.0.0.1');
