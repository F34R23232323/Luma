export const statuses: Record<
  string,
  { code: number; title: string; description: string; color: string; label: string }
> = {
  '400': {
    code: 400,
    title: 'A detail needs another look.',
    description:
      'This request could not be understood. Check the address or the information you entered, then try again.',
    color: '#d7bb8f',
    label: 'BAD REQUEST'
  },
  '401': {
    code: 401,
    title: 'Your key is waiting.',
    description: 'Sign in to your account to continue. Your session may have ended.',
    color: '#b7a1ff',
    label: 'SIGN IN REQUIRED'
  },
  '403': {
    code: 403,
    title: 'A space with a boundary.',
    description:
      'Your account does not have permission to open this resource. Ask its owner for access.',
    color: '#ed939c',
    label: 'ACCESS RESTRICTED'
  },
  '404': {
    code: 404,
    title: 'Outside the frame.',
    description:
      'This page could not be found. The address may be incomplete, or the item may no longer be available.',
    color: '#b7a1ff',
    label: 'NOT FOUND'
  },
  '410': {
    code: 410,
    title: 'A moment that has passed.',
    description:
      'This image or link has expired, been removed, or reached its sharing limit. Ask the owner for a new link.',
    color: '#d7bb8f',
    label: 'NO LONGER AVAILABLE'
  },
  '413': {
    code: 413,
    title: 'A little too much to hold.',
    description:
      'This file exceeds an upload or storage limit. Try a smaller image, or check your available storage.',
    color: '#e6b18d',
    label: 'FILE TOO LARGE'
  },
  '415': {
    code: 415,
    title: 'A different kind of file.',
    description:
      'This file format cannot be processed. Try a valid PNG, JPG, WebP or GIF. AVIF, HEIC and SVG are not supported.',
    color: '#80c6d9',
    label: 'UNSUPPORTED FORMAT'
  },
  '429': {
    code: 429,
    title: 'A little breathing room.',
    description: 'Too many requests arrived at once. Wait a moment before trying again.',
    color: '#8dd9be',
    label: 'PLEASE SLOW DOWN'
  },
  '500': {
    code: 500,
    title: 'An unexpected blur.',
    description:
      'Something went wrong while preparing this page. Try again; if it continues, contact your administrator.',
    color: '#ed939c',
    label: 'SOMETHING WENT WRONG'
  },
  '502': {
    code: 502,
    title: 'A momentary disconnect.',
    description: 'The services behind this page could not connect. Please try again shortly.',
    color: '#80c6d9',
    label: 'CONNECTION INTERRUPTED'
  },
  '503': {
    code: 503,
    title: 'A little time to refocus.',
    description:
      'This workspace is undergoing maintenance or is temporarily unavailable. Please return in a moment.',
    color: '#b7a1ff',
    label: 'TEMPORARILY UNAVAILABLE'
  },
  offline: {
    code: 503,
    title: 'Your space is still here.',
    description:
      'Reconnect to open your library, upload an image or check a shared link. Private images are not stored for offline access.',
    color: '#80c6d9',
    label: 'YOU ARE OFFLINE'
  },
  private: {
    code: 401,
    title: 'Some moments are personal.',
    description:
      'This image requires an authorized account. Sign in, or ask the owner to share access with you.',
    color: '#ceb1ff',
    label: 'PRIVATE IMAGE'
  },
  password: {
    code: 401,
    title: 'A little secret between you.',
    description:
      'This link is protected by a password. Open the original shared link and enter the password given to you by its owner.',
    color: '#d7bb8f',
    label: 'PASSWORD PROTECTED'
  },
  quota: {
    code: 413,
    title: 'Room for your next idea.',
    description:
      'Your storage quota has been reached. Free space by permanently removing items from trash, or ask your administrator for more storage.',
    color: '#e6b18d',
    label: 'STORAGE FULL'
  },
  'upload-failed': {
    code: 400,
    title: 'This one did not make it.',
    description:
      'Check your connection, file format and available storage. Return to the upload queue to retry the failed image; completed uploads are already saved.',
    color: '#ed939c',
    label: 'UPLOAD FAILED'
  }
};
