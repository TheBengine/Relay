// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/app_layout/nagbars/InstanceNoticeSchedule.ts

use crate::awaiting::user_area::InstanceNotice;
use base::wire::When;
use base::Str;

fn time_of(value: &Option<Str>) -> Option<f64> {
    When::parse(value.as_ref()?).map(When::ms)
}

pub fn is_instance_notice_live(notice: &InstanceNotice, now: f64) -> bool {
    time_of(&notice.starts_at).is_none_or(|starts_at| starts_at <= now)
        && time_of(&notice.ends_at).is_none_or(|ends_at| now < ends_at)
}

pub fn next_instance_notice_change_at(notice: &InstanceNotice, now: f64) -> Option<f64> {
    let times = [time_of(&notice.starts_at), time_of(&notice.ends_at)];
    times.into_iter().flatten().filter(|time| *time > now).reduce(f64::min)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule() {
        let at = |text: &str| When::parse(text).unwrap().ms();
        let notice = InstanceNotice {
            starts_at: Some("2026-12-23T10:00:00Z".into()),
            ends_at: Some("2026-12-23T12:00:00Z".into()),
            ..Default::default()
        };
        let (before, start, end) = (at("2026-12-23T09:00:00Z"), at("2026-12-23T10:00:00Z"), at("2026-12-23T12:00:00Z"));
        let live = |now| is_instance_notice_live(&notice, now);
        assert_eq!((live(before), live(start), live(end)), (false, true, false));
        let next = |now| next_instance_notice_change_at(&notice, now);
        assert_eq!((next(before), next(start), next(end)), (Some(start), Some(end), None));
        let always = InstanceNotice { starts_at: Some("soon".into()), ..Default::default() };
        assert!(is_instance_notice_live(&always, before) && next_instance_notice_change_at(&always, before).is_none());
    }
}
