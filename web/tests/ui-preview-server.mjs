// Only the SSR host check is served here. Browser API data is mocked per test.
import { createServer } from 'node:http';
createServer((request, response) => {
  response.setHeader('Content-Type', 'application/json');
  if (request.url?.startsWith('/api/v1/domain-host')) {
    response.end(JSON.stringify({ kind: 'application' }));
  } else {
    response.statusCode = 404;
    response.end('{}');
  }
}).listen(18081, '127.0.0.1');
