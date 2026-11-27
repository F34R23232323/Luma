"""Run against the isolated test deployment: python tests/image_slugs.py."""
import secrets
import unittest
from integration import BASE, Client, initialize


class ImageSlugs(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if BASE != 'http://localhost:18080':
            raise RuntimeError('Use the isolated test deployment.')
        cls.admin, _ = initialize()
        cls.credentials = dict(name='Slug tests', email=f'slug-{secrets.token_hex(6)}@example.test',
                               password=secrets.token_urlsafe(30), role='user')
        assert cls.admin.request('/api/v1/admin/users', 'POST', cls.credentials)[0] == 200
        cls.owner = Client()
        assert cls.owner.request('/api/v1/auth/login', 'POST', cls.credentials)[0] == 200

    @classmethod
    def tearDownClass(cls):
        assert cls.owner.request('/api/v1/account', 'DELETE', {
            'password': cls.credentials['password'], 'confirmation': cls.credentials['email']})[0] == 200

    def test_alias_delivery_uniqueness_ownership_and_access(self):
        status, image, _ = self.owner.upload(visibility='unlisted')
        self.assertEqual(status, 200)
        endpoint = '/api/v1/images/' + image['id']
        slug = 'art-' + secrets.token_hex(6)
        status, saved, _ = self.owner.request(endpoint, 'PATCH', {'custom_slug': slug.upper()})
        self.assertEqual(status, 200)
        self.assertEqual(saved['custom_slug'], slug)
        alias = '/i/' + slug + '.png'
        original = '/i/' + image['id'] + '.png'
        anon = Client()
        self.assertEqual(anon.request(alias, raw=True)[1], anon.request(original, raw=True)[1])
        self.assertEqual(anon.request('/i/' + slug + '.gif', raw=True)[0], 200)
        self.assertEqual(anon.request(alias + '?w=32', raw=True)[0], 200)
        self.assertEqual(self.admin.request(endpoint, 'PATCH', {'custom_slug': slug + '-stolen'})[0], 404)
        status, other, _ = self.owner.upload(visibility='unlisted')
        self.assertEqual(status, 200)
        self.assertEqual(self.owner.request('/api/v1/images/' + other['id'], 'PATCH', {'custom_slug': slug})[0], 409)
        for invalid in ['../art', 'a/b', 'a.png', '-art', 'a' * 81, image['id']]:
            self.assertEqual(self.owner.request(endpoint, 'PATCH', {'custom_slug': invalid})[0], 400)
        self.assertEqual(self.owner.request(endpoint, 'PATCH', {'visibility': 'private'})[0], 200)
        self.assertIn(anon.request(alias, raw=True)[0], [401, 404])
        self.assertEqual(self.owner.request(alias, raw=True)[0], 200)
        self.assertEqual(self.owner.request(endpoint, 'PATCH', {'visibility': 'unlisted'})[0], 200)
        self.assertEqual(self.owner.request(endpoint, 'DELETE')[0], 200)
        self.assertEqual(anon.request(alias, raw=True)[0], 404)
        self.assertEqual(self.owner.request(endpoint, 'PATCH', {'restore': True})[0], 200)
        self.assertEqual(anon.request(alias, raw=True)[0], 200)
        self.assertEqual(self.owner.request(endpoint, 'PATCH', {'custom_slug': ''})[0], 200)
        self.assertEqual(anon.request(alias, raw=True)[0], 404)
        self.assertEqual(anon.request(original, raw=True)[0], 200)


if __name__ == '__main__':
    unittest.main(verbosity=2)
