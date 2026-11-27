#!/usr/bin/env python3
"""Dry-run by default. Only direct, marked Luma v2 backup directories qualify."""
import argparse, datetime, json, pathlib, shutil
p=argparse.ArgumentParser();p.add_argument('directory',type=pathlib.Path);p.add_argument('--days',type=int,default=30);p.add_argument('--keep',type=int,default=7);p.add_argument('--apply',action='store_true');a=p.parse_args()
if a.days<1 or a.keep<1:p.error('Keep at least one day and one backup.')
backups=[]
for path in a.directory.iterdir():
    if path.is_symlink() or not path.is_dir():continue
    try:
        marker=json.loads((path/'backup.json').read_text())
        if marker.get('format')!=2 or not (path/'SHA256SUMS').is_file():continue
        timestamp=datetime.datetime.fromisoformat(marker['created_at'])
        if timestamp.tzinfo is None:continue
        backups.append((timestamp,path))
    except (OSError,ValueError,KeyError):continue
cutoff=datetime.datetime.now(datetime.timezone.utc)-datetime.timedelta(days=a.days)
for timestamp,path in sorted(backups,reverse=True)[a.keep:]:
    if timestamp<cutoff:
        print(('Removing ' if a.apply else 'Would remove ')+str(path))
        if a.apply:shutil.rmtree(path)
