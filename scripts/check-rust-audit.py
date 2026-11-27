#!/usr/bin/env python3
"""Keep the raw advisory report intact; apply a narrow, expiring reachability review."""
import datetime
import json
import pathlib
import sys

root = pathlib.Path(__file__).resolve().parents[1]
report = json.loads(pathlib.Path(sys.argv[1]).read_text())
policy = json.loads((root / "docs/dependency-policy.json").read_text())
today = datetime.date.today()
unexpected = []
for finding in report["vulnerabilities"]["list"]:
    advisory = finding["advisory"]["id"]
    package = finding["package"]
    review = next((r for r in policy["reviews"] if r["advisory"] == advisory
                   and r["package"] == package["name"]
                   and r["version"] == package["version"]), None)
    reviewed = review and today <= datetime.date.fromisoformat(review["review_until"])
    print(f"{advisory}: {package['name']} {package['version']}: "
          + ("reviewed public-key-only usage; see docs/DEPENDENCIES.md" if reviewed else "action required"))
    if not reviewed:
        unexpected.append(advisory)
for kind, warnings in report.get("warnings", {}).items():
    for warning in warnings:
        print(f"Dependency warning ({kind}): {warning['package']['name']} {warning['package']['version']}")
if unexpected:
    sys.exit("Unreviewed or expired dependency findings: " + ", ".join(unexpected))
print("No unreviewed dependency vulnerabilities. Raw findings remain in the audit report.")
