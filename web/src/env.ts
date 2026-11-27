import { defineEnvVars } from '@sveltejs/kit/env';

export const variables = defineEnvVars({
  API_URL: {
    description: 'Internal Axum API origin, read at runtime by the Node server.',
    schema: (value) => {
      const url = new URL(value || 'http://localhost:8080');
      if (!['http:', 'https:'].includes(url.protocol)) throw new Error('API_URL must use HTTP(S).');
      return url.origin;
    }
  }
});
