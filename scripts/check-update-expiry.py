#!/usr/bin/env python3
"""Warn before Relay's signed update metadata expires.

Reads the live timestamp/snapshot/targets for each published channel from the
gh-pages branch (no keys, no network beyond git) and exits 1 when any expires
within --warn-days. Run by .github/workflows/update-metadata-watch.yml daily;
the daily refresh task on the publisher PC should renew long before that.
"""
import argparse
import datetime as dt
import json
import subprocess
import sys

ROLES = ('timestamp.json', 'snapshot.json', 'targets.json', 'root.json')


def show(ref, path):
    result = subprocess.run(['git', 'show', f'{ref}:{path}'], capture_output=True)
    return result.stdout if result.returncode == 0 else None


def expiry(raw):
    value = json.loads(raw)['signed']['expires']
    return dt.datetime.strptime(value, '%Y-%m-%dT%H:%M:%SZ').replace(tzinfo=dt.timezone.utc)


def report(ref, now, warn_days, channels=('beta', 'stable', 'android')):
    lines, problems = [], []
    for channel in channels:
        timestamp = show(ref, f'updates/{channel}/metadata/timestamp.json')
        if timestamp is None:
            continue
        for role in ROLES:
            raw = show(ref, f'updates/{channel}/metadata/{role}')
            if raw is None:
                problems.append(f'{channel}/{role} is missing')
                continue
            when = expiry(raw)
            days = (when - now).total_seconds() / 86400
            # The root lives a year and is renewed by hand; warn well ahead.
            limit = warn_days if role != 'root.json' else max(warn_days, 120)
            lines.append(f'{channel}/{role}: expires {when:%Y-%m-%d %H:%M} UTC ({days:.1f} days)')
            if days < limit:
                problems.append(f'{channel}/{role} expires in {days:.1f} days ({when:%Y-%m-%d})')
    if not lines:
        problems.append('No published update channel found on ' + ref)
    return lines, problems


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--ref', default='origin/gh-pages')
    parser.add_argument('--warn-days', type=float, default=10)
    args = parser.parse_args()
    lines, problems = report(args.ref, dt.datetime.now(dt.timezone.utc), args.warn_days)
    print('\n'.join(lines))
    if problems:
        print('\nACTION NEEDED: ' + '; '.join(problems), file=sys.stderr)
        print('Renew with scripts/refresh-update-metadata.py on the publisher PC '
              '(or check the "Relay update metadata refresh" task log there).', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    sys.exit(main())
