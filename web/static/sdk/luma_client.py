"""Small dependency-free Python client for Luma's scoped personal API tokens.

Set LUMA_URL and LUMA_TOKEN in your environment. Upload requires `upload` scope;
listing requires `images:read`. Responses never log the credential.
"""
import json
import mimetypes
import os
import secrets
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path


class Luma:
    def __init__(self, base_url=None, token=None):
        self.base_url = (base_url or os.environ['LUMA_URL']).rstrip('/')
        self.token = token or os.environ['LUMA_TOKEN']
        parsed = urllib.parse.urlsplit(self.base_url)
        if parsed.scheme not in ('https', 'http') or not parsed.hostname or parsed.username is not None or parsed.password is not None or parsed.query or parsed.fragment or parsed.path not in ('', '/'):
            raise ValueError('Use the root HTTPS URL of your Luma instance (HTTP only for local development).')

    def request(self, path, method='GET', data=None, content_type='application/json'):
        if not path.startswith('/api/v1/') or any(c in path for c in '\r\n'):
            raise ValueError('Use an /api/v1/ path.')
        body = json.dumps(data).encode() if isinstance(data, (dict, list)) else data
        request = urllib.request.Request(self.base_url + path, data=body, method=method, headers={
            'Authorization': 'Bearer ' + self.token, 'Content-Type': content_type,
        })
        # A redirect must not forward a bearer credential to a different host.
        class NoRedirect(urllib.request.HTTPRedirectHandler):
            def redirect_request(self, *args, **kwargs):
                return None
        try:
            with urllib.request.build_opener(NoRedirect).open(request, timeout=60) as response:
                return json.load(response)
        except urllib.error.HTTPError as error:
            try:
                message = json.load(error).get('error', 'Request failed')
            except (ValueError, AttributeError):
                message = 'Request failed'
            raise RuntimeError(f'Luma returned {error.code}: {message}') from None

    def images(self, **filters):
        return self.request('/api/v1/images?' + urllib.parse.urlencode(filters))

    def upload(self, path, visibility='private', folder=None):
        file = Path(path)
        if file.stat().st_size > 20 * 1024 * 1024:
            raise ValueError('This simple uploader accepts files up to 20 MB.')
        boundary = 'luma-' + secrets.token_hex(24)
        name = file.name.replace('"', '_').replace('\r', '_').replace('\n', '_')
        mime = mimetypes.guess_type(name)[0] or 'application/octet-stream'
        body = (f'--{boundary}\r\nContent-Disposition: form-data; name="file"; filename="{name}"\r\nContent-Type: {mime}\r\n\r\n'.encode()
                + file.read_bytes() + f'\r\n--{boundary}--\r\n'.encode())
        query = {'visibility': visibility}
        if folder:
            query['folder'] = folder
        return self.request('/api/v1/upload?' + urllib.parse.urlencode(query), 'POST', body, 'multipart/form-data; boundary=' + boundary)


if __name__ == '__main__':
    import argparse
    parser = argparse.ArgumentParser(description='Upload one image using a scoped Luma API token.')
    parser.add_argument('file')
    parser.add_argument('--visibility', choices=['private', 'unlisted', 'public'], default='private')
    parser.add_argument('--folder')
    args = parser.parse_args()
    print(json.dumps(Luma().upload(args.file, args.visibility, args.folder), indent=2))
