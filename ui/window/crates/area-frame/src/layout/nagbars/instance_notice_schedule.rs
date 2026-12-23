// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/app_layout/nagbars/InstanceNoticeSchedule.ts

use crate::awaiting::user_area::InstanceNotice;
use base::wire::When;

pub fn is_instance_notice_live(notice: &InstanceNotice, now: f64) -> bool {
    notice.starts_at.map(When::ms).is_none_or(|starts_at| starts_at <= now)
        && notice.ends_at.map(When::ms).is_none_or(|ends_at| now < ends_at)
}

pub fn next_instance_notice_change_at(notice: &InstanceNotice, now: f64) -> Option<f64> {
    let times = [notice.starts_at.map(When::ms), notice.ends_at.map(When::ms)];
    times.into_iter().flatten().filter(|time| *time > now).reduce(f64::min)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule() {
        let at = |text: &str| When::parse(text).unwrap().ms();
        let notice = InstanceNotice {
            starts_at: When::parse("2026-12-23T10:00:00Z"),
            ends_at: When::parse("2026-12-23T12:00:00Z"),
            ..Default::default()
        };
        let (before, start, end) = (at("2026-12-23T09:00:00Z"), at("2026-12-23T10:00:00Z"), at("2026-12-23T12:00:00Z"));
        let live = |now| is_instance_notice_live(&notice, now);
        assert_eq!((live(before), live(start), live(end)), (false, true, false));
        let next = |now| next_instance_notice_change_at(&notice, now);
        assert_eq!((next(before), next(start), next(end)), (Some(start), Some(end), None));
        let always = InstanceNotice { starts_at: None, ..Default::default() };
        assert!(is_instance_notice_live(&always, before) && next_instance_notice_change_at(&always, before).is_none());
    }
}
