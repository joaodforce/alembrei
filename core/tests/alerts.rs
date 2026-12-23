use alembrei_core::{CoreError, Engine, PlannedAlert, Repeat, Strength};
use jiff::Timestamp;
use tempfile::TempDir;

const MINUTE: i64 = 60_000;
const SAO_PAULO: &str = "America/Sao_Paulo";

fn ms(text: &str) -> i64 {
    text.parse::<Timestamp>().unwrap().as_millisecond()
}

fn open(directory: &TempDir, zone: &str) -> std::sync::Arc<Engine> {
    Engine::open(directory.path().to_str().unwrap().into(), zone.into()).unwrap()
}

fn times(alerts: &[PlannedAlert]) -> Vec<i64> {
    alerts.iter().map(|alert| alert.fire_at_ms).collect()
}

#[test]
fn an_unanswered_reminder_repeats_then_stops() {
    let dir = TempDir::new().unwrap();
    let engine = open(&dir, SAO_PAULO);
    let now = ms("2026-12-23T12:00:00Z");
    let at = now + 2 * MINUTE;
    engine.add("Água".into(), Repeat::Once { at_ms: at }, Strength::Normal, now).unwrap();
    let expected = [at, at + 10 * MINUTE, at + 20 * MINUTE];
    assert_eq!(times(&engine.plan(now, 60).unwrap()), expected);
    assert_eq!(times(&engine.plan(at + MINUTE, 60).unwrap()), expected[1..]);
    assert!(engine.plan(at + 60 * MINUTE, 60).unwrap().is_empty());
}

#[test]
fn planning_again_keeps_the_same_ids() {
    let dir = TempDir::new().unwrap();
    let engine = open(&dir, SAO_PAULO);
    let now = ms("2026-12-23T12:00:00Z");
    engine.start_week_test("Teste".into(), now).unwrap();
    assert_eq!(engine.plan(now, 60).unwrap(), engine.plan(now, 60).unwrap());
}

#[test]
fn done_stops_today_but_not_tomorrow() {
    let dir = TempDir::new().unwrap();
    let engine = open(&dir, SAO_PAULO);
    let now = ms("2026-12-23T10:00:00Z");
    // 08:00 in São Paulo is 11:00 UTC.
    engine
        .add("Remédio".into(), Repeat::Daily { hour: 8, minute: 0 }, Strength::Critical, now)
        .unwrap();
    let first = engine.plan(now, 60).unwrap().remove(0);
    assert_eq!(first.fire_at_ms, ms("2026-12-23T11:00:00Z"));
    engine.done(first.id).unwrap();
    let next = engine.plan(first.fire_at_ms + MINUTE, 60).unwrap().remove(0);
    assert_eq!(next.fire_at_ms, ms("2026-12-24T11:00:00Z"));
}

#[test]
fn snooze_moves_the_alert_and_can_be_repeated() {
    let dir = TempDir::new().unwrap();
    let engine = open(&dir, SAO_PAULO);
    let now = ms("2026-12-23T12:00:00Z");
    engine.add("Lixo".into(), Repeat::Once { at_ms: now + MINUTE }, Strength::Normal, now).unwrap();
    let mut clock = now + MINUTE;
    let mut alert = engine.plan(now, 60).unwrap().remove(0);
    for _ in 0..3 {
        engine.snooze(alert.id, 10, clock).unwrap();
        alert = engine.plan(clock, 60).unwrap().remove(0);
        assert_eq!(alert.fire_at_ms, clock + 10 * MINUTE);
        clock = alert.fire_at_ms;
    }
    engine.done(alert.id).unwrap();
    assert!(engine.plan(clock, 60).unwrap().is_empty());
}

#[test]
fn snoozing_past_the_next_due_time_does_not_hide_it() {
    let dir = TempDir::new().unwrap();
    let engine = open(&dir, SAO_PAULO);
    let now = ms("2026-12-23T10:00:00Z");
    engine.add("Dose".into(), Repeat::Daily { hour: 8, minute: 0 }, Strength::Normal, now).unwrap();
    let first = engine.plan(now, 60).unwrap().remove(0);
    engine.snooze(first.id, 25 * 60, first.fire_at_ms).unwrap();
    let planned = times(&engine.plan(first.fire_at_ms, 60).unwrap());
    assert!(planned.contains(&ms("2026-12-24T11:00:00Z")));
    assert!(planned.contains(&ms("2026-12-24T12:00:00Z")));
}

#[test]
fn a_small_limit_still_covers_a_week() {
    let dir = TempDir::new().unwrap();
    let engine = open(&dir, SAO_PAULO);
    let now = ms("2026-12-23T12:00:00Z");
    engine.start_week_test("Teste".into(), now).unwrap();
    let all = engine.plan(now, 10_000).unwrap();
    let some = engine.plan(now, 60).unwrap();
    assert_eq!(some.len(), 60);
    assert!(times(&some).is_sorted());
    let week_end = now + 7 * 24 * 60 * MINUTE;
    let firsts = |alerts: &[PlannedAlert]| {
        alerts.iter().filter(|a| !a.is_repeat && a.fire_at_ms < week_end).count()
    };
    assert_eq!(firsts(&all), 42);
    assert_eq!(firsts(&some), 42);
    // The next alert keeps its repeats.
    assert!(some[1].is_repeat);
}

#[test]
fn daily_reminders_follow_the_clock_through_changes() {
    let dir = TempDir::new().unwrap();
    let engine = open(&dir, "America/New_York");
    // Clocks skip from 02:00 to 03:00 on March 14, 2027.
    let now = ms("2027-03-13T00:00:00Z");
    engine
        .add("Early".into(), Repeat::Daily { hour: 2, minute: 30 }, Strength::Normal, now)
        .unwrap();
    let planned = times(&engine.plan(now, 60).unwrap());
    assert!(planned.contains(&ms("2027-03-13T07:30:00Z")));
    assert!(planned.contains(&ms("2027-03-14T07:30:00Z")));
    assert!(planned.contains(&ms("2027-03-15T06:30:00Z")));
}

#[test]
fn travelling_moves_daily_reminders_to_the_new_local_time() {
    let dir = TempDir::new().unwrap();
    let engine = open(&dir, SAO_PAULO);
    let now = ms("2026-12-23T00:00:00Z");
    engine.add("Dose".into(), Repeat::Daily { hour: 8, minute: 0 }, Strength::Normal, now).unwrap();
    engine.set_time_zone("Europe/Lisbon".into()).unwrap();
    assert_eq!(engine.plan(now, 60).unwrap()[0].fire_at_ms, ms("2026-12-23T08:00:00Z"));
}

#[test]
fn everything_survives_a_restart() {
    let dir = TempDir::new().unwrap();
    let now = ms("2026-12-23T10:00:00Z");
    let before = {
        let engine = open(&dir, SAO_PAULO);
        engine.start_week_test("Teste".into(), now).unwrap();
        let first = engine.plan(now, 60).unwrap().remove(0);
        engine.done(first.id).unwrap();
        engine.plan(now, 60).unwrap()
    };
    assert_eq!(open(&dir, SAO_PAULO).plan(now, 60).unwrap(), before);
}

#[test]
fn the_report_counts_delays_and_missing_alerts() {
    let dir = TempDir::new().unwrap();
    let engine = open(&dir, SAO_PAULO);
    let now = ms("2026-12-23T12:00:00Z");
    engine.add("Água".into(), Repeat::Once { at_ms: now + MINUTE }, Strength::Normal, now).unwrap();
    let alerts = engine.plan(now, 60).unwrap();
    engine.delivered(alerts[0].id.clone(), alerts[0].fire_at_ms + 4_000).unwrap();
    engine.delivered(alerts[0].id.clone(), alerts[0].fire_at_ms + 90_000).unwrap();
    let report = engine.report(alerts[1].fire_at_ms + 2 * MINUTE);
    assert_eq!((report.delivered, report.missing, report.worst_delay_ms), (1, 1, 4_000));
}

#[test]
fn alerts_cancelled_in_time_are_not_missing() {
    let dir = TempDir::new().unwrap();
    let engine = open(&dir, SAO_PAULO);
    let now = ms("2026-12-23T12:00:00Z");
    engine.add("Água".into(), Repeat::Once { at_ms: now + MINUTE }, Strength::Normal, now).unwrap();
    let first = engine.plan(now, 60).unwrap().remove(0);
    engine.delivered(first.id.clone(), first.fire_at_ms).unwrap();
    engine.done(first.id).unwrap();
    engine.plan(first.fire_at_ms, 60).unwrap();
    assert_eq!(engine.report(now + 600 * MINUTE).missing, 0);
}

#[test]
fn bad_input_is_refused_or_ignored() {
    let dir = TempDir::new().unwrap();
    let engine = open(&dir, SAO_PAULO);
    let late = Repeat::Daily { hour: 24, minute: 0 };
    assert!(matches!(
        engine.add("x".into(), late, Strength::Normal, 0),
        Err(CoreError::InvalidTime)
    ));
    assert!(matches!(
        engine.set_time_zone("Mars/Olympus".into()),
        Err(CoreError::UnknownTimeZone(_))
    ));
    engine.done("nonsense".into()).unwrap();
    engine.done("99:0:0:0".into()).unwrap();
}
