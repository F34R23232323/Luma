// Isolated receiver on the test-only internal public-address Docker network.
import http from 'node:http';
const events = [];
const plans = new Map();
const server = http.createServer(async (request, response) => {
  const path = new URL(request.url, 'http://fixture').pathname;
  const chunks = []; let size = 0;
  for await (const chunk of request) { size += chunk.length; if (size > 65536) { response.writeHead(413).end(); return; } chunks.push(chunk); }
  const body = Buffer.concat(chunks).toString('utf8');
  if (path === '/control/events' && request.method === 'GET') {
    response.setHeader('Content-Type', 'application/json'); response.end(JSON.stringify(events)); return;
  }
  if (path === '/control/config' && request.method === 'POST') {
    const input = JSON.parse(body); plans.set(input.path, { statuses: input.statuses || [204], count: 0 });
    response.setHeader('Content-Type', 'application/json'); response.end('{}'); return;
  }
  if (path.startsWith('/receive/') && request.method === 'POST') {
    const plan = plans.get(path) || { statuses: [204], count: 0 }; plans.set(path, plan);
    const status = plan.statuses[Math.min(plan.count++, plan.statuses.length - 1)];
    events.push({ path, body, headers: { delivery: request.headers['x-luma-delivery'], timestamp: request.headers['x-luma-timestamp'], signature: request.headers['x-luma-signature'] }, status });
    if (events.length > 500) events.shift();
    if (status === 302) response.setHeader('Location', 'http://127.0.0.1/never-follow');
    response.writeHead(status).end(); return;
  }
  response.writeHead(404, { 'Content-Type': 'application/json' }).end('{}');
});
server.listen(80, '0.0.0.0');
