"""Retention may delete only old, marked direct children after keeping newest copies."""
import datetime,json,pathlib,subprocess,tempfile,unittest
ROOT=pathlib.Path(__file__).resolve().parents[1]
class Retention(unittest.TestCase):
 def test_retention_preserves_recent_unmarked_and_symlinked_data(self):
  with tempfile.TemporaryDirectory()as directory:
   root=pathlib.Path(directory);backups=root/'backups';backups.mkdir();old=[]
   for age in [1,2,45,60,90]:
    path=backups/str(age);path.mkdir();(path/'backup.json').write_text(json.dumps({'format':2,'created_at':(datetime.datetime.now(datetime.timezone.utc)-datetime.timedelta(days=age)).isoformat()}));(path/'SHA256SUMS').write_text('fixture');old.append(path)
   foreign=backups/'not-a-backup';foreign.mkdir();(foreign/'important').write_text('keep');outside=root/'external';outside.mkdir();(outside/'important').write_text('keep');(backups/'link').symlink_to(outside,target_is_directory=True)
   cmd=['python',str(ROOT/'scripts/retain-backups.py'),str(backups),'--days','30','--keep','3']
   result=subprocess.run(cmd,capture_output=True,text=True,check=True);self.assertIn('Would remove',result.stdout);self.assertTrue(all(p.exists()for p in old))
   subprocess.run(cmd+['--apply'],capture_output=True,text=True,check=True)
   self.assertTrue(all(p.exists()for p in old[:3]));self.assertTrue(all(not p.exists()for p in old[3:]));self.assertEqual((foreign/'important').read_text(),'keep');self.assertEqual((outside/'important').read_text(),'keep')
if __name__=='__main__':unittest.main(verbosity=2)
