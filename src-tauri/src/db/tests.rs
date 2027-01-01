//! Test del database locale: mapping IPC, query UI, sync state, dettaglio evento.
//! Girano su SQLite in memoria con le migrazioni reali.

use rusqlite::Connection;

use super::repo::*;
use super::sync_repo::*;
use crate::db::migrations;
use crate::error::AppError;
use crate::models::{
    Event, EventStatus, EventSyncStatus, NewAttendee, NewEvent, NewReminder, ProviderKind,
    RemoteEvent, RemoteEventRef, Settings, SyncResult,
};
use crate::time_format::TimeFormat;

fn setup() -> Connection {
    let mut conn = Connection::open_in_memory().unwrap();
    conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
    migrations::run(&mut conn).unwrap();
    conn.execute_batch(
        "INSERT INTO accounts (id, provider, name, email) VALUES ('a1', 'google', 'A', 'a@x.it');
         INSERT INTO calendars (id, account_id, remote_id, name) VALUES ('c1', 'a1', 'r1', 'Cal');
         INSERT INTO calendars (id, account_id, remote_id, name) VALUES ('c2', 'a1', 'r2', 'Cal2');",
    )
    .unwrap();
    conn
}

fn new_event(title: &str) -> NewEvent {
    NewEvent {
        calendar_id: "c1".into(),
        title: title.into(),
        description: None,
        location: None,
        conference_url: None,
        start: "2026-10-07T10:00:00+02:00".into(),
        end: "2026-10-07T11:00:00+02:00".into(),
        timezone: "Europe/Rome".into(),
        all_day: false,
        recurrence_rule: None,
        status: EventStatus::Busy,
        color: None,
        icon: None,
        pattern: None,
    }
}

fn create(conn: &Connection, title: &str) -> Event {
    insert_event(conn, &new_event(title), &[], &[])
        .unwrap()
        .event
}

/// Porta l'evento a `synced` con un remote_id, come dopo un push riuscito.
fn make_synced(conn: &Connection, id: &str, remote_id: &str, etag: &str) {
    conn.execute(
        "UPDATE events SET sync_status = 'synced', remote_id = ?1, etag = ?2 WHERE id = ?3",
        rusqlite::params![remote_id, etag, id],
    )
    .unwrap();
}

fn remote_event(remote_id: &str, title: &str, etag: &str) -> RemoteEvent {
    RemoteEvent {
        remote_id: remote_id.into(),
        title: title.into(),
        description: None,
        location: None,
        conference_url: Some("https://meet.example/abc".into()),
        start: "2026-10-07T10:00:00+02:00".into(),
        end: "2026-10-07T11:00:00+02:00".into(),
        timezone: "Europe/Rome".into(),
        all_day: false,
        recurrence_rule: None,
        status: EventStatus::Busy,
        etag: Some(etag.into()),
        remote_updated_at: Some("2026-10-07T08:00:00.000Z".into()),
        attendees: vec![],
        reminders: vec![],
        series_remote_id: None,
        original_start: None,
    }
}

fn day_range(conn: &Connection) -> Vec<Event> {
    list_events(conn, "2026-10-07T00:00:00Z", "2026-10-08T00:00:00Z").unwrap()
}

// ---------------------------------------------------------------------------
// (a) Mapping: JSON esatto inviato dal frontend (src/types/index.ts)
// ---------------------------------------------------------------------------

#[test]
fn frontend_payloads_deserialize() {
    // Campi opzionali a null, come li serializza il frontend.
    let new_event: NewEvent = serde_json::from_str(
        r#"{"calendar_id":"c1","title":"Riunione","description":null,"location":null,
            "conference_url":null,"start":"2026-10-07T10:00:00+02:00",
            "end":"2026-10-07T11:00:00+02:00","timezone":"Europe/Rome","all_day":false,
            "recurrence_rule":null,"status":"busy"}"#,
    )
    .unwrap();
    assert_eq!(new_event.status, EventStatus::Busy);
    assert!(new_event.conference_url.is_none());

    // Frontend che non invia ancora conference_url: il campo e' opzionale.
    let legacy: NewEvent = serde_json::from_str(
        r#"{"calendar_id":"c1","title":"x","description":null,"location":null,
            "start":"2026-10-07","end":"2026-10-08","timezone":"Europe/Rome","all_day":true,
            "recurrence_rule":null,"status":"free"}"#,
    )
    .unwrap();
    assert!(legacy.all_day);

    let event: Event = serde_json::from_str(
        r#"{"id":"e1","calendar_id":"c1","remote_id":null,"title":"Riunione","description":null,
            "location":null,"conference_url":"https://meet.google.com/abc-defg-hij",
            "start":"2026-10-07T10:00:00+02:00","end":"2026-10-07T11:00:00+02:00",
            "timezone":"Europe/Rome","all_day":false,"recurrence_rule":null,"status":"busy",
            "etag":null,"updated_at":null,"sync_status":"pending_create",
            "local_updated_at":null,"remote_updated_at":null}"#,
    )
    .unwrap();
    assert_eq!(event.sync_status, EventSyncStatus::PendingCreate);
    assert!(event.updated_at.is_none());

    let attendee: NewAttendee = serde_json::from_str(r#"{"email":"a@b.it","name":null}"#).unwrap();
    assert!(attendee.name.is_none());
    let reminder: NewReminder =
        serde_json::from_str(r#"{"minutes_before":10,"type":"popup"}"#).unwrap();
    assert_eq!(reminder.r#type, "popup");

    // Valori fuori contratto vengono rifiutati.
    assert!(serde_json::from_str::<Event>(r#"{"status":"maybe"}"#).is_err());
}

#[test]
fn event_serializes_with_contract_names() {
    let conn = setup();
    let detail = insert_event(
        &conn,
        &new_event("Uno"),
        &[NewAttendee {
            email: "a@b.it".into(),
            name: None,
        }],
        &[NewReminder {
            minutes_before: 15,
            r#type: "email".into(),
        }],
    )
    .unwrap();
    let json = serde_json::to_value(&detail).unwrap();
    assert!(json["event"]["conference_url"].is_null());
    assert_eq!(json["event"]["sync_status"], "pending_create");
    assert_eq!(json["attendees"][0]["status"], "needs_action");
    assert!(json["attendees"][0]["name"].is_null());
    assert_eq!(json["reminders"][0]["type"], "email");
    assert_eq!(json["reminders"][0]["minutes_before"], 15);
}

// ---------------------------------------------------------------------------
// Query UI e modalita' locale
// ---------------------------------------------------------------------------

#[test]
fn create_list_search_delete_roundtrip() {
    let conn = setup();
    let ev = create(&conn, "Riunione commerciale");
    assert_eq!(ev.sync_status, EventSyncStatus::PendingCreate);

    assert_eq!(day_range(&conn).len(), 1);
    assert_eq!(search_events(&conn, "commerc").unwrap().len(), 1);

    assert!(!delete_event(&conn, &ev.id).unwrap());
    assert!(day_range(&conn).is_empty());
    assert!(search_events(&conn, "commerc").unwrap().is_empty());
}

#[test]
fn search_matches_attendees_and_follows_their_changes() {
    let conn = setup();
    let ev = insert_event(
        &conn,
        &new_event("Call"),
        &[attendee("giulia.verdi@example.com")],
        &[],
    )
    .unwrap()
    .event;
    assert_eq!(search_events(&conn, "giulia").unwrap().len(), 1);

    // Gli array sostituiscono i partecipanti: il vecchio non si trova piu', il nuovo si'.
    update_event(&conn, &ev, &[attendee("luca@example.com")], &[]).unwrap();
    assert!(search_events(&conn, "giulia").unwrap().is_empty());
    assert_eq!(search_events(&conn, "luca").unwrap().len(), 1);
}

#[test]
fn update_synced_event_becomes_pending_update() {
    let conn = setup();
    let ev = create(&conn, "Uno");
    make_synced(&conn, &ev.id, "x", "e1");
    let mut ev = get_event(&conn, &ev.id).unwrap();
    ev.title = "Due".into();
    let updated = update_event(&conn, &ev, &[], &[]).unwrap().event;
    assert_eq!(updated.sync_status, EventSyncStatus::PendingUpdate);
    assert!(delete_event(&conn, &ev.id).unwrap());
    assert_eq!(
        get_event(&conn, &ev.id).unwrap().sync_status,
        EventSyncStatus::PendingDelete
    );
}

#[test]
fn local_account_is_idempotent_and_events_stay_synced() {
    let conn = setup();
    let account = create_local_account(&conn, "Questo computer", "Personale").unwrap();
    assert_eq!(account.provider, ProviderKind::Local);
    let again = create_local_account(&conn, "Altro nome", "Personale").unwrap();
    assert_eq!(again.id, account.id);

    let calendars: Vec<_> = list_calendars(&conn)
        .unwrap()
        .into_iter()
        .filter(|c| c.account_id == account.id)
        .collect();
    assert_eq!(calendars.len(), 1);
    assert_eq!(calendars[0].name, "Personale");
    assert!(calendars[0].visible && !calendars[0].read_only);

    let mut new = new_event("Locale");
    new.calendar_id = calendars[0].id.clone();
    let ev = insert_event(&conn, &new, &[], &[]).unwrap().event;
    assert_eq!(ev.sync_status, EventSyncStatus::Synced);
    let mut edited = ev.clone();
    edited.title = "Locale 2".into();
    assert_eq!(
        update_event(&conn, &edited, &[], &[])
            .unwrap()
            .event
            .sync_status,
        EventSyncStatus::Synced
    );
    assert!(!delete_event(&conn, &ev.id).unwrap());
    assert!(get_event(&conn, &ev.id).is_err());

    let extra = create_calendar(&conn, &account.id, "Lavoro", "#ff0000").unwrap();
    assert_eq!(extra.name, "Lavoro");
    // "a1" e' l'account google creato da setup(): non ammesso.
    assert!(create_calendar(&conn, "a1", "X", "#000000").is_err());
}

// ---------------------------------------------------------------------------
// (b) Sync state
// ---------------------------------------------------------------------------

#[test]
fn cursor_roundtrip_per_calendar() {
    let conn = setup();
    assert_eq!(get_cursor(&conn, "a1", Some("c1")).unwrap(), None);

    set_cursor(&conn, "a1", Some("c1"), Some("tok-1")).unwrap();
    set_cursor(&conn, "a1", Some("c2"), Some("tok-2")).unwrap();
    assert_eq!(
        get_cursor(&conn, "a1", Some("c1")).unwrap().as_deref(),
        Some("tok-1")
    );
    assert_eq!(
        get_cursor(&conn, "a1", Some("c2")).unwrap().as_deref(),
        Some("tok-2")
    );

    // Aggiornamento in place (nessuna riga duplicata) e reset a None.
    set_cursor(&conn, "a1", Some("c1"), Some("tok-3")).unwrap();
    assert_eq!(
        get_cursor(&conn, "a1", Some("c1")).unwrap().as_deref(),
        Some("tok-3")
    );
    set_cursor(&conn, "a1", Some("c1"), None).unwrap();
    assert_eq!(get_cursor(&conn, "a1", Some("c1")).unwrap(), None);
    let rows: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_state", [], |r| r.get(0))
        .unwrap();
    assert_eq!(rows, 2);

    // Stato a livello di account (calendar_id NULL).
    set_cursor(&conn, "a1", None, Some("acct")).unwrap();
    assert_eq!(
        get_cursor(&conn, "a1", None).unwrap().as_deref(),
        Some("acct")
    );
}

#[test]
fn apply_sync_result_upserts_and_deletes() {
    let mut conn = setup();
    let cal = get_calendar(&conn, "c1").unwrap();

    let result = SyncResult {
        full_snapshot: false,
        upserts: vec![
            remote_event("r-1", "Remoto", "e1"),
            remote_event("r-2", "Altro", "e1"),
        ],
        deletions: vec![],
        next_cursor: Some("cur-1".into()),
        reconciled_series: vec![],
    };
    let stats = apply_sync_result(&mut conn, &cal, &result).unwrap();
    assert_eq!(stats.inserted, 2);
    let events = day_range(&conn);
    assert_eq!(events.len(), 2);
    assert!(events
        .iter()
        .all(|e| e.sync_status == EventSyncStatus::Synced));
    assert_eq!(
        events[0].conference_url.as_deref(),
        Some("https://meet.example/abc")
    );
    assert_eq!(
        get_cursor(&conn, "a1", Some("c1")).unwrap().as_deref(),
        Some("cur-1")
    );

    // Upsert di un evento esistente + cancellazione dell'altro.
    let result = SyncResult {
        full_snapshot: false,
        upserts: vec![remote_event("r-1", "Remoto v2", "e2")],
        deletions: vec!["r-2".into()],
        next_cursor: Some("cur-2".into()),
        reconciled_series: vec![],
    };
    let stats = apply_sync_result(&mut conn, &cal, &result).unwrap();
    assert_eq!((stats.overwritten, stats.deleted), (1, 1));
    let events = day_range(&conn);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].title, "Remoto v2");
    assert_eq!(
        get_cursor(&conn, "a1", Some("c1")).unwrap().as_deref(),
        Some("cur-2")
    );
}

#[test]
fn server_wins_but_preserves_pending_local_edit() {
    let mut conn = setup();
    let cal = get_calendar(&conn, "c1").unwrap();
    apply_sync_result(
        &mut conn,
        &cal,
        &SyncResult {
            upserts: vec![remote_event("r-1", "Originale", "e1")],
            ..Default::default()
        },
    )
    .unwrap();
    let id = day_range(&conn)[0].id.clone();

    // Modifica locale in attesa di push.
    let mut local = get_event(&conn, &id).unwrap();
    local.title = "Modifica locale".into();
    update_event(&conn, &local, &[], &[]).unwrap();

    // Il server rimanda lo stesso etag: nessuna modifica remota, la modifica locale resta intatta.
    let stats = apply_sync_result(
        &mut conn,
        &cal,
        &SyncResult {
            upserts: vec![remote_event("r-1", "Originale", "e1")],
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!((stats.kept_local, stats.conflicts), (1, 0));
    let ev = get_event(&conn, &id).unwrap();
    assert_eq!(ev.title, "Modifica locale");
    assert_eq!(ev.sync_status, EventSyncStatus::PendingUpdate);

    // Il server ha una versione diversa: vince il server, ma la versione locale scartata
    // viene salvata in event_conflicts.
    let stats = apply_sync_result(
        &mut conn,
        &cal,
        &SyncResult {
            upserts: vec![remote_event("r-1", "Cambiato dal server", "e2")],
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!((stats.overwritten, stats.conflicts), (1, 1));
    let ev = get_event(&conn, &id).unwrap();
    assert_eq!(ev.title, "Cambiato dal server");
    assert_eq!(ev.sync_status, EventSyncStatus::Synced);
    let (reason, snapshot): (String, String) = conn
        .query_row(
            "SELECT reason, local_snapshot FROM event_conflicts WHERE event_id = ?1",
            [&id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(reason, "remote_changed");
    assert!(snapshot.contains("Modifica locale"));
}

#[test]
fn remote_delete_of_pending_update_is_recorded() {
    let mut conn = setup();
    let cal = get_calendar(&conn, "c1").unwrap();
    apply_sync_result(
        &mut conn,
        &cal,
        &SyncResult {
            upserts: vec![remote_event("r-1", "Originale", "e1")],
            ..Default::default()
        },
    )
    .unwrap();
    let id = day_range(&conn)[0].id.clone();
    let mut local = get_event(&conn, &id).unwrap();
    local.title = "Modifica locale".into();
    update_event(&conn, &local, &[], &[]).unwrap();

    let stats = apply_sync_result(
        &mut conn,
        &cal,
        &SyncResult {
            deletions: vec!["r-1".into()],
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!((stats.deleted, stats.conflicts), (1, 1));
    assert!(get_event(&conn, &id).is_err());
    let reason: String = conn
        .query_row(
            "SELECT reason FROM event_conflicts WHERE event_id = ?1",
            [&id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(reason, "remote_deleted");
}

#[test]
fn mark_pushed_syncs_unless_edited_meanwhile() {
    let conn = setup();
    let pushed = RemoteEventRef {
        remote_id: "r-9".into(),
        etag: Some("e9".into()),
        remote_updated_at: Some("2026-10-07T08:00:00.000Z".into()),
    };

    // Push senza modifiche intermedie: l'evento diventa synced.
    let ev = create(&conn, "Nuovo");
    mark_pushed(&conn, &ev.id, ev.local_updated_at.as_deref(), &pushed).unwrap();
    let ev = get_event(&conn, &ev.id).unwrap();
    assert_eq!(ev.sync_status, EventSyncStatus::Synced);
    assert_eq!(ev.remote_id.as_deref(), Some("r-9"));
    assert_eq!(ev.etag.as_deref(), Some("e9"));

    // L'utente modifica mentre il push e' in volo: resta pending_update con i nuovi remote_id/etag.
    let mut local = get_event(&conn, &ev.id).unwrap();
    let sent_version = local.local_updated_at.clone();
    local.title = "Modificato durante il push".into();
    std::thread::sleep(std::time::Duration::from_millis(5));
    update_event(&conn, &local, &[], &[]).unwrap();
    let pushed2 = RemoteEventRef {
        etag: Some("e10".into()),
        ..pushed
    };
    mark_pushed(&conn, &ev.id, sent_version.as_deref(), &pushed2).unwrap();
    let ev = get_event(&conn, &ev.id).unwrap();
    assert_eq!(ev.sync_status, EventSyncStatus::PendingUpdate);
    assert_eq!(ev.etag.as_deref(), Some("e10"));
}

// ---------------------------------------------------------------------------
// (c) EventDetail
// ---------------------------------------------------------------------------

fn attendee(email: &str) -> NewAttendee {
    NewAttendee {
        email: email.into(),
        name: Some("Nome".into()),
    }
}

fn reminder(minutes: i64, kind: &str) -> NewReminder {
    NewReminder {
        minutes_before: minutes,
        r#type: kind.into(),
    }
}

#[test]
fn event_detail_create_replace_and_cascade() {
    let conn = setup();
    let mut new = new_event("Con ospiti");
    new.conference_url = Some("https://teams.microsoft.com/l/meetup-join/x".into());
    let detail = insert_event(
        &conn,
        &new,
        &[attendee("a@b.it"), attendee("c@d.it")],
        &[reminder(10, "popup")],
    )
    .unwrap();
    assert_eq!(detail.attendees.len(), 2);
    assert_eq!(detail.reminders.len(), 1);
    assert!(detail.attendees.iter().all(|a| a.status == "needs_action"));
    assert_eq!(
        detail.event.conference_url.as_deref(),
        Some("https://teams.microsoft.com/l/meetup-join/x")
    );
    assert_eq!(
        get_event_detail(&conn, &detail.event.id)
            .unwrap()
            .attendees
            .len(),
        2
    );

    // Gli array sostituiscono quelli esistenti.
    let updated = update_event(
        &conn,
        &detail.event,
        &[attendee("solo@uno.it")],
        &[reminder(5, "email"), reminder(60, "popup")],
    )
    .unwrap();
    assert_eq!(updated.attendees.len(), 1);
    assert_eq!(updated.attendees[0].email, "solo@uno.it");
    assert_eq!(updated.reminders.len(), 2);
    assert_eq!(updated.reminders[0].minutes_before, 5);
    let attendee_rows: i64 = conn
        .query_row("SELECT COUNT(*) FROM attendees", [], |r| r.get(0))
        .unwrap();
    assert_eq!(attendee_rows, 1);

    // Delete a cascata (pending_create: cancellazione fisica).
    assert!(!delete_event(&conn, &detail.event.id).unwrap());
    let rows: i64 = conn
        .query_row(
            "SELECT (SELECT COUNT(*) FROM attendees) + (SELECT COUNT(*) FROM reminders)",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(rows, 0);
}

#[test]
fn children_only_change_marks_synced_event_pending_update() {
    let conn = setup();
    let ev = create(&conn, "Solo ospiti");
    make_synced(&conn, &ev.id, "r-1", "e1");
    let ev = get_event(&conn, &ev.id).unwrap();
    let detail = update_event(&conn, &ev, &[attendee("nuovo@x.it")], &[]).unwrap();
    assert_eq!(detail.event.sync_status, EventSyncStatus::PendingUpdate);
}

#[test]
fn invalid_children_are_rejected_before_writing() {
    let conn = setup();
    for (attendees, reminders) in [
        (vec![attendee("")], vec![]),
        (vec![attendee("senza-chiocciola")], vec![]),
        (vec![], vec![reminder(-1, "popup")]),
        (vec![], vec![reminder(40_321, "popup")]),
        (vec![], vec![reminder(10, "sms")]),
    ] {
        let err = insert_event(&conn, &new_event("X"), &attendees, &reminders).unwrap_err();
        assert_eq!(err.code(), "invalid_input");
    }
    // Estremi validi.
    insert_event(
        &conn,
        &new_event("Ok"),
        &[],
        &[reminder(0, "popup"), reminder(40_320, "email")],
    )
    .unwrap();
    // Nulla e' stato scritto dalle chiamate rifiutate.
    let events: i64 = conn
        .query_row("SELECT COUNT(*) FROM events", [], |r| r.get(0))
        .unwrap();
    assert_eq!(events, 1);
}

#[test]
fn validation_matches_frontend_rules() {
    let conn = setup();
    let bad_attendees = [
        vec![attendee("a@b")],
        vec![attendee("a b@c.it")],
        vec![attendee("a@@c.it")],
        vec![attendee("a@.it")],
        vec![attendee("a@c.")],
        vec![attendee("x@y.it"), attendee(" X@Y.IT ")],
    ];
    for attendees in bad_attendees {
        let err = insert_event(&conn, &new_event("X"), &attendees, &[]).unwrap_err();
        assert_eq!(err.code(), "invalid_input");
    }
    for url in [
        "ftp://x.it",
        "javascript:alert(1)",
        "meet.google.com/abc",
        "https://",
        "https:///x",
    ] {
        let mut ev = new_event("X");
        ev.conference_url = Some(url.into());
        assert!(insert_event(&conn, &ev, &[], &[]).is_err(), "{url}");
    }
    let mut ev = new_event("Ok");
    ev.conference_url = Some("  HTTPS://meet.example/abc ".into());
    let stored = insert_event(&conn, &ev, &[attendee("a@b.it")], &[]).unwrap();
    assert_eq!(
        stored.event.conference_url.as_deref(),
        Some("HTTPS://meet.example/abc")
    );
    // Stringa vuota = nessun link.
    let mut ev = new_event("Vuoto");
    ev.conference_url = Some("  ".into());
    assert!(insert_event(&conn, &ev, &[], &[])
        .unwrap()
        .event
        .conference_url
        .is_none());
}

#[test]
fn update_preserves_rsvp_status_of_existing_attendees() {
    let conn = setup();
    let detail = insert_event(
        &conn,
        &new_event("RSVP"),
        &[attendee("alice@x.it"), attendee("bob@x.it")],
        &[],
    )
    .unwrap();
    // Risposte arrivate dal provider.
    conn.execute(
        "UPDATE attendees SET status = 'accepted' WHERE email = 'alice@x.it'",
        [],
    )
    .unwrap();
    conn.execute(
        "UPDATE attendees SET status = 'declined' WHERE email = 'bob@x.it'",
        [],
    )
    .unwrap();

    // Modifica locale: Alice con maiuscole diverse, Bob rimosso, Carla nuova.
    let updated = update_event(
        &conn,
        &detail.event,
        &[attendee("Alice@X.it"), attendee("carla@x.it")],
        &[],
    )
    .unwrap();
    let status = |email: &str| {
        updated
            .attendees
            .iter()
            .find(|a| a.email.eq_ignore_ascii_case(email))
            .map(|a| a.status.clone())
    };
    assert_eq!(status("alice@x.it").as_deref(), Some("accepted"));
    assert_eq!(status("carla@x.it").as_deref(), Some("needs_action"));
    assert_eq!(status("bob@x.it"), None);

    // Bob riaggiunto dopo la rimozione e' un nuovo partecipante: needs_action.
    let again = update_event(&conn, &updated.event, &[attendee("bob@x.it")], &[]).unwrap();
    assert_eq!(again.attendees[0].status, "needs_action");
}

// ---------------------------------------------------------------------------
// list_events: indici per ramo e casi limite (eventi lunghi, ricorrenti)
// ---------------------------------------------------------------------------

#[test]
fn list_events_branches_use_their_own_index() {
    let conn = setup();
    let sql = format!("EXPLAIN QUERY PLAN {}", list_events_sql());
    let mut stmt = conn.prepare(&sql).unwrap();
    let plan: Vec<String> = stmt
        .query_map(rusqlite::params![0_i64, 1_i64], |r| r.get::<_, String>(3))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let plan = plan.join("\n");
    for index in [
        "idx_events_range",
        "idx_events_long",
        "idx_events_recurring",
    ] {
        assert!(plan.contains(index), "{index} non usato:\n{plan}");
    }
}

#[test]
fn list_events_includes_long_and_recurring_events_started_before_window() {
    let conn = setup();
    // Evento di 60 giorni (> MAX_SPAN) iniziato ben prima della finestra del 7 ott 2026.
    let mut long = new_event("Lungo");
    long.start = "2026-08-01T00:00:00+02:00".into();
    long.end = "2026-09-30T23:59:00+02:00".into();
    long.all_day = true;
    let long_in = {
        // Fa sovrapporre la finestra: termina il 31 ott.
        let mut e = long.clone();
        e.title = "Lungo che copre la finestra".into();
        e.start = "2026-08-15T00:00:00+02:00".into();
        e.end = "2026-10-31T00:00:00+01:00".into();
        e
    };
    insert_event(&conn, &long, &[], &[]).unwrap(); // finito prima della finestra: escluso
    insert_event(&conn, &long_in, &[], &[]).unwrap();

    // Serie settimanale (mercoledi) iniziata quasi due anni prima: l'occorrenza del 7 ott compare.
    let mut rec = new_event("Ricorrente");
    rec.start = "2025-01-08T09:00:00+01:00".into();
    rec.end = "2025-01-08T10:00:00+01:00".into();
    rec.recurrence_rule = Some("FREQ=WEEKLY".into());
    insert_event(&conn, &rec, &[], &[]).unwrap();

    // Evento breve fuori finestra (dopo) ed evento breve dentro.
    let mut after = new_event("Dopo");
    after.start = "2026-10-20T10:00:00+02:00".into();
    after.end = "2026-10-20T11:00:00+02:00".into();
    insert_event(&conn, &after, &[], &[]).unwrap();
    create(&conn, "Dentro");

    let titles: Vec<String> = day_range(&conn).into_iter().map(|e| e.title).collect();
    assert_eq!(
        titles,
        vec!["Lungo che copre la finestra", "Ricorrente", "Dentro"]
    );
}

// ---------------------------------------------------------------------------
// Impostazioni e prossimo evento (tray)
// ---------------------------------------------------------------------------

#[test]
fn settings_default_and_roundtrip() {
    let conn = setup();
    let defaults = get_settings(&conn).unwrap();
    assert_eq!(
        (
            defaults.start_on_login,
            defaults.start_minimized,
            defaults.close_to_tray
        ),
        (false, false, true)
    );

    assert_eq!(
        (
            defaults.week_start,
            defaults.work_start,
            defaults.work_end,
            defaults.default_duration
        ),
        (1, 540, 1080, 60)
    );
    assert_eq!(defaults.default_calendar_id, None);
    // ADR 024: numero della settimana attivo, festivita' e fasi lunari spente.
    assert_eq!(
        (
            defaults.show_week_numbers,
            defaults.holiday_country.clone(),
            defaults.show_moon_phases
        ),
        (true, None, false)
    );

    let changed = Settings {
        start_on_login: true,
        start_minimized: true,
        close_to_tray: false,
        week_start: 0,
        work_start: 480,
        work_end: 1050,
        default_duration: 30,
        default_calendar_id: Some("c2".into()),
        language: "fr".into(),
        show_week_numbers: false,
        holiday_country: Some("IT".into()),
        show_moon_phases: true,
        time_format: "12h".into(),
        default_reminder: Some(15),
    };
    set_settings(&conn, &changed).unwrap();
    assert_eq!(get_settings(&conn).unwrap(), changed);
    // Nessuna riga duplicata dopo un secondo salvataggio.
    set_settings(&conn, &changed).unwrap();
    let rows: i64 = conn
        .query_row("SELECT COUNT(*) FROM app_settings", [], |r| r.get(0))
        .unwrap();
    assert_eq!(rows, 14);

    // Flag di stato indipendente dalle impostazioni.
    assert!(!get_flag(&conn, FLAG_TRAY_NOTICE_SHOWN).unwrap());
    set_flag(&conn, FLAG_TRAY_NOTICE_SHOWN).unwrap();
    assert!(get_flag(&conn, FLAG_TRAY_NOTICE_SHOWN).unwrap());
    assert_eq!(get_settings(&conn).unwrap(), changed);

    // JSON del contratto.
    let json = serde_json::to_value(&defaults).unwrap();
    assert_eq!(json["close_to_tray"], true);
    assert_eq!(json["start_on_login"], false);
    assert_eq!(json["show_week_numbers"], true);
    assert!(json["holiday_country"].is_null());
    assert_eq!(json["time_format"], "system");
    assert!(json["default_reminder"].is_null());

    // Un JSON senza le chiavi di ADR 024, 026 e 027 (frontend precedente) prende i default.
    let mut legacy = serde_json::to_value(&defaults).unwrap();
    for key in [
        "show_week_numbers",
        "holiday_country",
        "show_moon_phases",
        "time_format",
        "default_reminder",
    ] {
        legacy.as_object_mut().unwrap().remove(key);
    }
    let parsed: Settings = serde_json::from_value(legacy).unwrap();
    assert_eq!(parsed, defaults);
}

fn event_at(conn: &Connection, title: &str, calendar: &str, start: &str, end: &str) -> Event {
    let mut ev = new_event(title);
    ev.calendar_id = calendar.into();
    ev.start = start.into();
    ev.end = end.into();
    insert_event(conn, &ev, &[], &[]).unwrap().event
}

#[test]
fn settings_reject_out_of_range_and_drop_stale_default_calendar() {
    let conn = setup();
    let base = get_settings(&conn).unwrap();
    let bad = [
        Settings {
            week_start: 2,
            ..base.clone()
        },
        Settings {
            work_start: 600,
            work_end: 600,
            ..base.clone()
        },
        Settings {
            work_start: 545,
            ..base.clone()
        },
        Settings {
            work_end: 1470,
            ..base.clone()
        },
        Settings {
            default_duration: 50,
            ..base.clone()
        },
        Settings {
            default_calendar_id: Some("missing".into()),
            ..base.clone()
        },
        Settings {
            holiday_country: Some("it".into()),
            ..base.clone()
        },
        Settings {
            holiday_country: Some("ITA".into()),
            ..base.clone()
        },
        Settings {
            time_format: "am/pm".into(),
            ..base.clone()
        },
        Settings {
            default_reminder: Some(7),
            ..base.clone()
        },
    ];
    for s in bad {
        assert!(
            matches!(set_settings(&conn, &s), Err(AppError::InvalidInput(_))),
            "{s:?}"
        );
    }
    assert_eq!(get_settings(&conn).unwrap(), base);

    conn.execute("UPDATE calendars SET read_only = 1 WHERE id = 'c1'", [])
        .unwrap();
    let ro = Settings {
        default_calendar_id: Some("c1".into()),
        ..base.clone()
    };
    assert!(set_settings(&conn, &ro).is_err());

    // Il calendario predefinito rimosso dopo il salvataggio non blocca i salvataggi successivi.
    set_settings(
        &conn,
        &Settings {
            default_calendar_id: Some("c2".into()),
            ..base.clone()
        },
    )
    .unwrap();
    conn.execute("DELETE FROM calendars WHERE id = 'c2'", [])
        .unwrap();
    let after = get_settings(&conn).unwrap();
    assert_eq!(after.default_calendar_id, None);
    set_settings(
        &conn,
        &Settings {
            default_duration: 45,
            ..after
        },
    )
    .unwrap();
}

#[test]
fn next_event_skips_hidden_and_finished_and_includes_running() {
    let conn = setup();
    let now = crate::timeutil::parse_ts("2026-10-07T12:00:00Z").unwrap();
    assert!(next_event(&conn, now).unwrap().is_none());

    // Finito (termina alle 11:00): escluso.
    event_at(
        &conn,
        "Finito",
        "c1",
        "2026-10-07T10:00:00Z",
        "2026-10-07T11:00:00Z",
    );
    assert!(next_event(&conn, now).unwrap().is_none());

    // Futuro ma in calendario nascosto: escluso.
    set_calendar_visibility(&conn, "c2", false).unwrap();
    event_at(
        &conn,
        "Nascosto",
        "c2",
        "2026-10-07T13:00:00Z",
        "2026-10-07T14:00:00Z",
    );
    assert!(next_event(&conn, now).unwrap().is_none());

    // Futuro visibile piu' lontano.
    event_at(
        &conn,
        "Domani",
        "c1",
        "2026-10-08T09:00:00Z",
        "2026-10-08T10:00:00Z",
    );
    assert_eq!(next_event(&conn, now).unwrap().unwrap().title, "Domani");

    // Futuro visibile piu' vicino: vince.
    event_at(
        &conn,
        "Oggi pomeriggio",
        "c1",
        "2026-10-07T15:00:00Z",
        "2026-10-07T16:00:00Z",
    );
    assert_eq!(
        next_event(&conn, now).unwrap().unwrap().title,
        "Oggi pomeriggio"
    );

    // In corso (11:30-12:30): incluso e prima del successivo.
    event_at(
        &conn,
        "In corso",
        "c1",
        "2026-10-07T11:30:00Z",
        "2026-10-07T12:30:00Z",
    );
    assert_eq!(next_event(&conn, now).unwrap().unwrap().title, "In corso");

    // Un evento cancellato (pending_delete) non conta.
    let running = next_event(&conn, now).unwrap().unwrap();
    make_synced(&conn, &running.id, "r-run", "e1");
    delete_event(&conn, &running.id).unwrap();
    assert_eq!(
        next_event(&conn, now).unwrap().unwrap().title,
        "Oggi pomeriggio"
    );
}

#[test]
fn next_event_label_formats_today_other_day_all_day_and_truncation() {
    use chrono::{DateTime, FixedOffset};
    let now: DateTime<FixedOffset> =
        DateTime::parse_from_rfc3339("2026-10-07T09:00:00+02:00").unwrap();
    let base = |title: &str, start: &str, all_day: bool| {
        let mut ev = new_event(title);
        ev.start = start.into();
        ev.end = start.into();
        ev.all_day = all_day;
        let conn = setup();
        let mut e = insert_event(&conn, &ev, &[], &[]).unwrap().event;
        e.all_day = all_day;
        e
    };
    // 15:30 +02:00 = oggi, ora locale 15:30.
    let today = base("Riunione commerciale", "2026-10-07T15:30:00+02:00", false);
    assert_eq!(
        crate::tray::next_event_label(&today, now, TimeFormat::H24),
        "15:30 Riunione commerciale"
    );
    // Altro giorno: data abbreviata + ora.
    let other = base("Demo", "2026-10-09T08:05:00+02:00", false);
    assert_eq!(
        crate::tray::next_event_label(&other, now, TimeFormat::H24),
        "Fri 09 Oct 08:05 Demo"
    );
    // Il fuso di visualizzazione e' quello di `now`: 23:30 UTC del 7 = 01:30 dell'8 in +02:00.
    let tz = base("Notte", "2026-10-07T23:30:00+00:00", false);
    assert_eq!(
        crate::tray::next_event_label(&tz, now, TimeFormat::H24),
        "Thu 08 Oct 01:30 Notte"
    );
    // A giornata intera: solo data.
    let all_day = base("Ferie", "2026-10-12T00:00:00+02:00", true);
    assert_eq!(
        crate::tray::next_event_label(&all_day, now, TimeFormat::H24),
        "Mon 12 Oct Ferie"
    );
    // Titolo lungo troncato a 40 caratteri (con ellissi).
    let long = base(&"x".repeat(80), "2026-10-07T15:30:00+02:00", false);
    let label = crate::tray::next_event_label(&long, now, TimeFormat::H24);
    assert_eq!(label.chars().count(), "15:30 ".len() + 40);
    assert!(label.ends_with('…'));
}

// ---------------------------------------------------------------------------
// Ricorrenze (stage 5)
// ---------------------------------------------------------------------------

fn series(conn: &Connection, title: &str, start: &str, end: &str, rule: &str) -> Event {
    let mut ev = new_event(title);
    ev.start = start.into();
    ev.end = end.into();
    ev.recurrence_rule = Some(rule.into());
    insert_event(conn, &ev, &[], &[]).unwrap().event
}

fn range(conn: &Connection, from: &str, to: &str) -> Vec<Event> {
    list_events(conn, from, to).unwrap()
}

fn starts(events: &[Event]) -> Vec<&str> {
    events.iter().map(|e| e.start.as_str()).collect()
}

#[test]
fn weekly_series_with_multiple_byday() {
    let conn = setup();
    series(
        &conn,
        "Standup",
        "2026-10-05T10:00:00+02:00",
        "2026-10-05T10:15:00+02:00",
        "RRULE:FREQ=WEEKLY;BYDAY=MO,WE,FR",
    );
    let events = range(
        &conn,
        "2026-10-05T00:00:00+02:00",
        "2026-10-19T00:00:00+02:00",
    );
    assert_eq!(
        starts(&events),
        vec![
            "2026-10-05T10:00:00+02:00",
            "2026-10-07T10:00:00+02:00",
            "2026-10-09T10:00:00+02:00",
            "2026-10-12T10:00:00+02:00",
            "2026-10-14T10:00:00+02:00",
            "2026-10-16T10:00:00+02:00",
        ]
    );
    // Stesso id della serie, occurrence_start valorizzato, durata mantenuta.
    assert!(events
        .iter()
        .all(|e| e.occurrence_start.as_deref() == Some(e.start.as_str())));
    assert_eq!(events[1].end, "2026-10-07T10:15:00+02:00");
    assert!(events.iter().all(|e| e.id == events[0].id));
}

#[test]
fn monthly_series() {
    let conn = setup();
    series(
        &conn,
        "Report",
        "2026-01-15T10:00:00+01:00",
        "2026-01-15T11:00:00+01:00",
        "RRULE:FREQ=MONTHLY;BYMONTHDAY=15",
    );
    let events = range(&conn, "2026-10-01T00:00:00Z", "2026-12-31T00:00:00Z");
    assert_eq!(
        starts(&events),
        vec![
            "2026-10-15T10:00:00+02:00",
            "2026-11-15T10:00:00+01:00",
            "2026-12-15T10:00:00+01:00"
        ]
    );
}

#[test]
fn exdate_removes_occurrences() {
    let conn = setup();
    // 12 ott 10:00+02:00 = 08:00Z.
    series(
        &conn,
        "Settimanale",
        "2026-10-05T10:00:00+02:00",
        "2026-10-05T11:00:00+02:00",
        "RRULE:FREQ=WEEKLY\nEXDATE:20261012T080000Z",
    );
    let events = range(
        &conn,
        "2026-10-05T00:00:00+02:00",
        "2026-10-26T00:00:00+02:00",
    );
    assert_eq!(
        starts(&events),
        vec!["2026-10-05T10:00:00+02:00", "2026-10-19T10:00:00+02:00"]
    );

    // All-day: EXDATE a data, output a data.
    let mut ev = new_event("Ferie");
    ev.start = "2026-10-05".into();
    ev.end = "2026-10-06".into();
    ev.all_day = true;
    ev.recurrence_rule = Some("RRULE:FREQ=DAILY;COUNT=5\nEXDATE:20261007".into());
    insert_event(&conn, &ev, &[], &[]).unwrap();
    let days: Vec<_> = range(&conn, "2026-10-01T00:00:00Z", "2026-10-31T00:00:00Z")
        .into_iter()
        .filter(|e| e.title == "Ferie")
        .map(|e| (e.start, e.end))
        .collect();
    assert_eq!(
        days,
        vec![
            ("2026-10-05".to_string(), "2026-10-06".to_string()),
            ("2026-10-06".to_string(), "2026-10-07".to_string()),
            ("2026-10-08".to_string(), "2026-10-09".to_string()),
            ("2026-10-09".to_string(), "2026-10-10".to_string()),
        ]
    );
}

#[test]
fn weekly_series_keeps_local_time_across_dst_change() {
    let conn = setup();
    // 19 ott 2026 (CEST, +02:00); l'ora legale finisce il 25 ott 2026.
    series(
        &conn,
        "Lunedi alle 9",
        "2026-10-19T09:00:00+02:00",
        "2026-10-19T10:00:00+02:00",
        "RRULE:FREQ=WEEKLY;COUNT=3",
    );
    let events = range(&conn, "2026-10-19T00:00:00Z", "2026-11-30T00:00:00Z");
    assert_eq!(
        starts(&events),
        vec![
            "2026-10-19T09:00:00+02:00",
            "2026-10-26T09:00:00+01:00", // dopo il cambio: sempre le 09:00 a Roma
            "2026-11-02T09:00:00+01:00",
        ]
    );
    assert_eq!(events[1].end, "2026-10-26T10:00:00+01:00");
}

#[test]
fn series_is_capped_at_500_occurrences() {
    let conn = setup();
    series(
        &conn,
        "Ogni giorno",
        "2025-01-01T09:00:00+01:00",
        "2025-01-01T09:30:00+01:00",
        "RRULE:FREQ=DAILY",
    );
    let events = range(&conn, "2025-01-01T00:00:00Z", "2028-01-01T00:00:00Z");
    assert_eq!(events.len(), 500);
    assert_eq!(events[0].start, "2025-01-01T09:00:00+01:00");
}

#[test]
fn legacy_rule_without_prefix_is_expanded() {
    let conn = setup();
    series(
        &conn,
        "Legacy",
        "2026-10-05T10:00:00+02:00",
        "2026-10-05T11:00:00+02:00",
        "FREQ=WEEKLY;BYDAY=MO",
    );
    series(
        &conn,
        "CRLF",
        "2026-10-06T10:00:00+02:00",
        "2026-10-06T11:00:00+02:00",
        "RRULE:FREQ=WEEKLY\r\nEXDATE:20261013T080000Z",
    );
    let events = range(
        &conn,
        "2026-10-05T00:00:00+02:00",
        "2026-10-20T00:00:00+02:00",
    );
    // Legacy: lunedi 5, 12, 19 ott. CRLF: martedi 6, (13 escluso), 20 ott fuori finestra.
    assert_eq!(events.iter().filter(|e| e.title == "Legacy").count(), 3);
    assert_eq!(events.iter().filter(|e| e.title == "CRLF").count(), 1);
}

#[test]
fn invalid_rule_falls_back_to_base_event() {
    let conn = setup();
    series(
        &conn,
        "Rotta",
        "2026-10-05T10:00:00+02:00",
        "2026-10-05T11:00:00+02:00",
        "RRULE:FREQ=BOGUS",
    );
    let mut bad_tz = new_event("Fuso errato");
    bad_tz.recurrence_rule = Some("RRULE:FREQ=DAILY".into());
    bad_tz.timezone = "Mars/Olympus".into();
    insert_event(&conn, &bad_tz, &[], &[]).unwrap();

    let events = range(&conn, "2026-10-01T00:00:00Z", "2026-12-01T00:00:00Z");
    let broken: Vec<_> = events.iter().filter(|e| e.title == "Rotta").collect();
    assert_eq!(broken.len(), 1);
    assert!(broken[0].occurrence_start.is_none());
    assert_eq!(
        events.iter().filter(|e| e.title == "Fuso errato").count(),
        1
    );
}

#[test]
fn delete_occurrence_adds_exdate() {
    let conn = setup();
    let account = create_local_account(&conn, "PC", "Personale").unwrap();
    let cal = list_calendars(&conn)
        .unwrap()
        .into_iter()
        .find(|c| c.account_id == account.id)
        .unwrap();
    let mut ev = new_event("Locale ricorrente");
    ev.calendar_id = cal.id.clone();
    ev.start = "2026-10-05T10:00:00+02:00".into();
    ev.end = "2026-10-05T11:00:00+02:00".into();
    ev.recurrence_rule = Some("RRULE:FREQ=WEEKLY".into());
    let id = insert_event(&conn, &ev, &[], &[]).unwrap().event.id;

    let window = ("2026-10-05T00:00:00+02:00", "2026-10-27T00:00:00+01:00");
    assert_eq!(range(&conn, window.0, window.1).len(), 4);
    // Calendario local: nessun sync richiesto, stato synced.
    assert!(!delete_occurrence(&conn, &id, "2026-10-12T10:00:00+02:00").unwrap());
    let left = range(&conn, window.0, window.1);
    assert_eq!(
        starts(&left),
        vec![
            "2026-10-05T10:00:00+02:00",
            "2026-10-19T10:00:00+02:00",
            "2026-10-26T10:00:00+01:00"
        ]
    );
    assert_eq!(
        get_event(&conn, &id).unwrap().sync_status,
        EventSyncStatus::Synced
    );
    // Idempotente: la EXDATE non si duplica.
    delete_occurrence(&conn, &id, "2026-10-12T10:00:00+02:00").unwrap();
    let rule = get_event(&conn, &id).unwrap().recurrence_rule.unwrap();
    assert_eq!(rule.matches("EXDATE").count(), 1);

    // Evento non ricorrente / inesistente / data non valida: errore.
    let single = create(&conn, "Singolo");
    assert!(delete_occurrence(&conn, &single.id, "2026-10-07T10:00:00+02:00").is_err());
    assert!(delete_occurrence(&conn, "nope", "2026-10-07T10:00:00+02:00").is_err());
    assert!(delete_occurrence(&conn, &id, "non-una-data").is_err());
}

#[test]
fn delete_occurrence_on_remote_event_marks_pending_update() {
    let conn = setup();
    let ev = series(
        &conn,
        "Remota",
        "2026-10-05T10:00:00+02:00",
        "2026-10-05T11:00:00+02:00",
        "RRULE:FREQ=WEEKLY",
    );
    make_synced(&conn, &ev.id, "r-series", "e1");
    assert!(delete_occurrence(&conn, &ev.id, "2026-10-12T10:00:00+02:00").unwrap());
    assert_eq!(
        get_event(&conn, &ev.id).unwrap().sync_status,
        EventSyncStatus::PendingUpdate
    );

    // Se e' ancora pending_create resta tale.
    let fresh = series(
        &conn,
        "Nuova",
        "2026-10-05T10:00:00+02:00",
        "2026-10-05T11:00:00+02:00",
        "RRULE:FREQ=WEEKLY",
    );
    delete_occurrence(&conn, &fresh.id, "2026-10-12T10:00:00+02:00").unwrap();
    assert_eq!(
        get_event(&conn, &fresh.id).unwrap().sync_status,
        EventSyncStatus::PendingCreate
    );
}

#[test]
fn next_event_uses_expanded_occurrences() {
    let conn = setup();
    let now = crate::timeutil::parse_ts("2026-10-07T12:00:00Z").unwrap();
    series(
        &conn,
        "Settimanale",
        "2026-10-05T10:00:00+02:00",
        "2026-10-05T11:00:00+02:00",
        "RRULE:FREQ=WEEKLY",
    );
    // Il lunedi base e' passato: la prossima occorrenza e' il 12 ott.
    let next = next_event(&conn, now).unwrap().unwrap();
    assert_eq!(next.start, "2026-10-12T10:00:00+02:00");
    assert_eq!(
        next.occurrence_start.as_deref(),
        Some("2026-10-12T10:00:00+02:00")
    );

    // Un evento singolo piu vicino vince sulla serie.
    event_at(
        &conn,
        "Domani",
        "c1",
        "2026-10-08T09:00:00Z",
        "2026-10-08T10:00:00Z",
    );
    assert_eq!(next_event(&conn, now).unwrap().unwrap().title, "Domani");
}

// ---------------------------------------------------------------------------
// Promemoria (stage 7)
// ---------------------------------------------------------------------------

use crate::reminders::{
    conference_service, due_reminders, mark_fired, notification_lines, DueReminder,
};

fn popup(minutes: i64) -> NewReminder {
    reminder(minutes, "popup")
}

fn with_reminders(
    conn: &Connection,
    title: &str,
    calendar: &str,
    start: &str,
    end: &str,
    reminders: &[NewReminder],
) -> Event {
    let mut ev = new_event(title);
    ev.calendar_id = calendar.into();
    ev.start = start.into();
    ev.end = end.into();
    insert_event(conn, &ev, &[], reminders).unwrap().event
}

fn at(value: &str) -> i64 {
    crate::timeutil::parse_ts(value).unwrap()
}

#[test]
fn reminder_fires_once_per_occurrence() {
    let conn = setup();
    let now = at("2026-10-07T12:00:00Z");
    with_reminders(
        &conn,
        "Call",
        "c1",
        "2026-10-07T12:10:00Z",
        "2026-10-07T12:40:00Z",
        &[popup(10)],
    );

    let due = due_reminders(&conn, now).unwrap();
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].title, "Call");
    mark_fired(&conn, &due[0]).unwrap();
    // Una volta sola, anche ai controlli successivi.
    assert!(due_reminders(&conn, now).unwrap().is_empty());
    assert!(due_reminders(&conn, now + 30).unwrap().is_empty());
}

#[test]
fn reminder_not_due_yet_and_stale_ones_are_discarded() {
    let conn = setup();
    let now = at("2026-10-07T12:00:00Z");
    // Fuoco alle 12:20: non ancora.
    with_reminders(
        &conn,
        "Futuro",
        "c1",
        "2026-10-07T12:30:00Z",
        "2026-10-07T13:00:00Z",
        &[popup(10)],
    );
    // Fuoco alle 11:45 (15 minuti fa): arretrato, scartato.
    with_reminders(
        &conn,
        "Vecchio",
        "c1",
        "2026-10-07T11:55:00Z",
        "2026-10-07T13:00:00Z",
        &[popup(10)],
    );
    assert!(due_reminders(&conn, now).unwrap().is_empty());

    // Fuoco alle 11:55 (5 minuti fa): ancora entro i 10 minuti, anche a evento iniziato.
    with_reminders(
        &conn,
        "Recente",
        "c1",
        "2026-10-07T12:05:00Z",
        "2026-10-07T13:00:00Z",
        &[popup(10)],
    );
    let due = due_reminders(&conn, now).unwrap();
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].title, "Recente");

    // Occorrenza gia finita: nessun avviso.
    with_reminders(
        &conn,
        "Finito",
        "c1",
        "2026-10-07T11:00:00Z",
        "2026-10-07T11:30:00Z",
        &[popup(0)],
    );
    let later = due_reminders(&conn, at("2026-10-07T11:35:00Z")).unwrap();
    assert!(later.iter().all(|d| d.title != "Finito"));
}

#[test]
fn reminder_skips_email_type_and_hidden_calendars() {
    let conn = setup();
    let now = at("2026-10-07T12:00:00Z");
    with_reminders(
        &conn,
        "Email",
        "c1",
        "2026-10-07T12:10:00Z",
        "2026-10-07T12:40:00Z",
        &[reminder(10, "email")],
    );
    with_reminders(
        &conn,
        "Nascosto",
        "c2",
        "2026-10-07T12:10:00Z",
        "2026-10-07T12:40:00Z",
        &[popup(10)],
    );
    set_calendar_visibility(&conn, "c2", false).unwrap();
    assert!(due_reminders(&conn, now).unwrap().is_empty());
    set_calendar_visibility(&conn, "c2", true).unwrap();
    assert_eq!(due_reminders(&conn, now).unwrap().len(), 1);
}

#[test]
fn editing_an_event_does_not_refire_a_shown_reminder() {
    let conn = setup();
    let now = at("2026-10-07T12:00:00Z");
    let ev = with_reminders(
        &conn,
        "Call",
        "c1",
        "2026-10-07T12:10:00Z",
        "2026-10-07T12:40:00Z",
        &[popup(10)],
    );
    let due = due_reminders(&conn, now).unwrap();
    mark_fired(&conn, &due[0]).unwrap();

    // update_event ricrea i promemoria con id nuovi: la chiave e evento + minuti + occorrenza.
    let mut edited = get_event(&conn, &ev.id).unwrap();
    edited.title = "Call (rinviata di poco)".into();
    update_event(&conn, &edited, &[], &[popup(10)]).unwrap();
    assert!(due_reminders(&conn, now).unwrap().is_empty());
}

#[test]
fn recurring_reminder_fires_per_occurrence() {
    let conn = setup();
    let mut ev = new_event("Daily");
    ev.start = "2026-10-06T14:10:00+02:00".into();
    ev.end = "2026-10-06T14:40:00+02:00".into();
    ev.recurrence_rule = Some("RRULE:FREQ=DAILY".into());
    insert_event(&conn, &ev, &[], &[popup(10)]).unwrap();

    // 7 ott 12:00Z: l'occorrenza delle 14:10+02:00 (12:10Z) ha il fuoco adesso.
    let now = at("2026-10-07T12:00:00Z");
    let due = due_reminders(&conn, now).unwrap();
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].start_ts, at("2026-10-07T12:10:00Z"));
    mark_fired(&conn, &due[0]).unwrap();
    assert!(due_reminders(&conn, now).unwrap().is_empty());

    // Il giorno dopo scatta l'occorrenza successiva.
    let tomorrow = due_reminders(&conn, now + 86_400).unwrap();
    assert_eq!(tomorrow.len(), 1);
    assert_eq!(tomorrow[0].start_ts, at("2026-10-08T12:10:00Z"));
}

#[test]
fn notification_text_and_service_detection() {
    use chrono::{DateTime, FixedOffset};
    let now: DateTime<FixedOffset> =
        DateTime::parse_from_rfc3339("2026-10-07T14:00:00+02:00").unwrap();
    let mut due = DueReminder {
        event_id: "e".into(),
        title: "Call".into(),
        minutes_before: 10,
        start_ts: at("2026-10-07T12:10:00Z"),
        end_ts: at("2026-10-07T12:40:00Z"),
        conference_url: Some("https://meet.google.com/abc-defg-hij".into()),
    };
    let (line1, line2) = notification_lines(&due, now, TimeFormat::H24);
    assert_eq!(line1, "in 10 minutes · 14:10–14:40");
    assert_eq!(line2.as_deref(), Some("Google Meet"));
    assert_eq!(
        notification_lines(&due, now, TimeFormat::H12).0,
        "in 10 minutes · 2:10 PM–2:40 PM"
    );

    due.start_ts = at("2026-10-07T12:01:00Z");
    assert!(notification_lines(&due, now, TimeFormat::H24)
        .0
        .starts_with("in 1 minute "));
    due.start_ts = at("2026-10-07T11:59:00Z");
    assert!(notification_lines(&due, now, TimeFormat::H24)
        .0
        .starts_with("now "));
    due.conference_url = None;
    assert_eq!(notification_lines(&due, now, TimeFormat::H24).1, None);

    assert_eq!(
        conference_service("https://us02web.zoom.us/j/123?pwd=x"),
        Some("Zoom")
    );
    assert_eq!(
        conference_service("https://teams.microsoft.com/l/meetup-join/x"),
        Some("Microsoft Teams")
    );
    assert_eq!(
        conference_service("https://acme.webex.com/meet/x"),
        Some("Webex")
    );
    assert_eq!(conference_service("https://example.com/zoom.us"), None);
    assert_eq!(
        conference_service("https://notmeet.google.com.evil.io/x"),
        None
    );
}

// ---------------------------------------------------------------------------
// Eccezioni e divisione delle serie (ADR 013)
// ---------------------------------------------------------------------------

/// Serie settimanale del lunedi' alle 10:00 dal 5 ottobre 2026.
fn monday_series(conn: &Connection, rule: &str) -> Event {
    series(
        conn,
        "Settimanale",
        "2026-10-05T10:00:00+02:00",
        "2026-10-05T11:00:00+02:00",
        rule,
    )
}

fn fields(title: &str, start: &str, end: &str, rule: Option<&str>) -> NewEvent {
    let mut ev = new_event(title);
    ev.start = start.into();
    ev.end = end.into();
    ev.recurrence_rule = rule.map(Into::into);
    ev
}

fn october(conn: &Connection) -> Vec<(String, String)> {
    range(
        conn,
        "2026-10-01T00:00:00+02:00",
        "2026-11-01T00:00:00+01:00",
    )
    .into_iter()
    .map(|e| (e.start, e.title))
    .collect()
}

#[test]
fn exception_replaces_its_occurrence_and_is_updated_in_place() {
    let conn = setup();
    let s = monday_series(&conn, "RRULE:FREQ=WEEKLY;COUNT=3");
    let moved = fields(
        "Spostata",
        "2026-10-13T11:00:00+02:00",
        "2026-10-13T12:00:00+02:00",
        None,
    );
    let ex = update_occurrence(
        &conn,
        &s.id,
        "2026-10-12T10:00:00+02:00",
        &moved,
        &[attendee("a@b.it")],
        &[],
    )
    .unwrap();
    assert_eq!(ex.event.series_id.as_deref(), Some(s.id.as_str()));
    assert_eq!(
        ex.event.original_start.as_deref(),
        Some("2026-10-12T10:00:00+02:00")
    );
    assert_eq!(ex.event.sync_status, EventSyncStatus::PendingCreate);
    assert_eq!(ex.attendees.len(), 1);
    assert_eq!(
        october(&conn),
        vec![
            ("2026-10-05T10:00:00+02:00".into(), "Settimanale".into()),
            ("2026-10-13T11:00:00+02:00".into(), "Spostata".into()),
            ("2026-10-19T10:00:00+02:00".into(), "Settimanale".into()),
        ]
    );

    // Stessa occorrenza (anche con un altro offset): si aggiorna l'eccezione, non se ne crea un'altra.
    let again = fields(
        "Ancora",
        "2026-10-13T15:00:00+02:00",
        "2026-10-13T16:00:00+02:00",
        None,
    );
    let ex2 = update_occurrence(&conn, &s.id, "2026-10-12T08:00:00Z", &again, &[], &[]).unwrap();
    assert_eq!(ex2.event.id, ex.event.id);
    assert_eq!(
        october(&conn)[1],
        ("2026-10-13T15:00:00+02:00".into(), "Ancora".into())
    );

    // L'eccezione sostituisce l'occorrenza anche per il prossimo evento del tray.
    let next = next_event(&conn, at("2026-10-12T00:00:00Z"))
        .unwrap()
        .unwrap();
    assert_eq!(next.title, "Ancora");
}

#[test]
fn update_occurrence_rejects_instants_that_are_not_occurrences() {
    let conn = setup();
    let s = monday_series(&conn, "RRULE:FREQ=WEEKLY\nEXDATE:20261012T080000Z");
    let f = fields(
        "X",
        "2026-10-13T10:00:00+02:00",
        "2026-10-13T11:00:00+02:00",
        None,
    );
    for not_occurrence in ["2026-10-13T10:00:00+02:00", "2026-10-12T10:00:00+02:00"] {
        assert!(matches!(
            update_occurrence(&conn, &s.id, not_occurrence, &f, &[], &[]),
            Err(AppError::InvalidInput(_))
        ));
    }
}

#[test]
fn delete_occurrence_drops_the_exception_and_adds_exdate() {
    let conn = setup();
    let s = monday_series(&conn, "RRULE:FREQ=WEEKLY;COUNT=3");
    let f = fields(
        "Spostata",
        "2026-10-13T11:00:00+02:00",
        "2026-10-13T12:00:00+02:00",
        None,
    );
    update_occurrence(&conn, &s.id, "2026-10-12T10:00:00+02:00", &f, &[], &[]).unwrap();
    delete_occurrence(&conn, &s.id, "2026-10-12T10:00:00+02:00").unwrap();
    let left: Vec<_> = october(&conn).into_iter().map(|(start, _)| start).collect();
    assert_eq!(
        left,
        vec!["2026-10-05T10:00:00+02:00", "2026-10-19T10:00:00+02:00"]
    );
    assert!(get_event(&conn, &s.id)
        .unwrap()
        .recurrence_rule
        .unwrap()
        .contains("EXDATE:20261012T080000Z"));
}

#[test]
fn split_with_until_moves_later_exdates_and_drops_later_exceptions() {
    let conn = setup();
    let s = monday_series(&conn, "RRULE:FREQ=WEEKLY\nEXDATE:20261026T090000Z");
    let late = fields(
        "Eccezione",
        "2026-11-03T10:00:00+01:00",
        "2026-11-03T11:00:00+01:00",
        None,
    );
    update_occurrence(&conn, &s.id, "2026-11-02T10:00:00+01:00", &late, &[], &[]).unwrap();

    let tail = fields(
        "Nuova",
        "2026-10-19T09:00:00+02:00",
        "2026-10-19T10:00:00+02:00",
        Some("RRULE:FREQ=WEEKLY\nEXDATE:20261026T090000Z"),
    );
    let created = split_series(&conn, &s.id, "2026-10-19T10:00:00+02:00", &tail, &[], &[]).unwrap();
    let head = get_event(&conn, &s.id).unwrap().recurrence_rule.unwrap();
    assert_eq!(head, "RRULE:FREQ=WEEKLY;UNTIL=20261019T075959Z");
    assert_eq!(
        created.event.recurrence_rule.as_deref(),
        Some("RRULE:FREQ=WEEKLY\nEXDATE:20261026T090000Z")
    );
    let events = range(
        &conn,
        "2026-10-01T00:00:00+02:00",
        "2026-11-10T00:00:00+01:00",
    );
    let got: Vec<_> = events
        .iter()
        .map(|e| (e.start.as_str(), e.title.as_str()))
        .collect();
    // La EXDATE del 26 (10:00+01:00 = 09:00Z) non tocca la nuova serie alle 09:00+01:00: resta.
    assert_eq!(
        got,
        vec![
            ("2026-10-05T10:00:00+02:00", "Settimanale"),
            ("2026-10-12T10:00:00+02:00", "Settimanale"),
            ("2026-10-19T09:00:00+02:00", "Nuova"),
            ("2026-10-26T09:00:00+01:00", "Nuova"),
            ("2026-11-02T09:00:00+01:00", "Nuova"),
            ("2026-11-09T09:00:00+01:00", "Nuova"),
        ]
    );
}

#[test]
fn split_with_count_divides_the_count() {
    let conn = setup();
    let s = series(
        &conn,
        "Corso",
        "2026-10-05T18:00:00+02:00",
        "2026-10-05T19:00:00+02:00",
        "RRULE:FREQ=DAILY;COUNT=5\nEXDATE:20261006T160000Z",
    );
    let tail = fields(
        "Corso B",
        "2026-10-07T18:30:00+02:00",
        "2026-10-07T19:30:00+02:00",
        Some("RRULE:FREQ=DAILY;COUNT=5\nEXDATE:20261006T160000Z"),
    );
    let created = split_series(&conn, &s.id, "2026-10-07T18:00:00+02:00", &tail, &[], &[]).unwrap();
    // Il 6 e' escluso ma conta comunque per COUNT (RFC 5545): 2 istanze generate prima, 3 dopo.
    assert_eq!(
        get_event(&conn, &s.id).unwrap().recurrence_rule.as_deref(),
        Some("RRULE:FREQ=DAILY;COUNT=2\nEXDATE:20261006T160000Z")
    );
    assert_eq!(
        created.event.recurrence_rule.as_deref(),
        Some("RRULE:FREQ=DAILY;COUNT=3")
    );
    let got: Vec<_> = october(&conn).into_iter().map(|(start, _)| start).collect();
    assert_eq!(
        got,
        vec![
            "2026-10-05T18:00:00+02:00",
            "2026-10-07T18:30:00+02:00",
            "2026-10-08T18:30:00+02:00",
            "2026-10-09T18:30:00+02:00",
        ]
    );
}

#[test]
fn split_on_first_occurrence_edits_the_whole_series() {
    let conn = setup();
    let s = monday_series(&conn, "RRULE:FREQ=WEEKLY;COUNT=2");
    let f = fields(
        "Rinominata",
        "2026-10-05T10:00:00+02:00",
        "2026-10-05T11:00:00+02:00",
        Some("RRULE:FREQ=WEEKLY;COUNT=2"),
    );
    let out = split_series(&conn, &s.id, "2026-10-05T10:00:00+02:00", &f, &[], &[]).unwrap();
    assert_eq!(out.event.id, s.id);
    let all = october(&conn);
    assert_eq!(all.len(), 2);
    assert!(all.iter().all(|(_, t)| t == "Rinominata"));
}

#[test]
fn truncate_series_ends_it_before_the_occurrence() {
    let conn = setup();
    let s = monday_series(&conn, "RRULE:FREQ=WEEKLY");
    assert!(truncate_series(&conn, &s.id, "2026-10-19T10:00:00+02:00").unwrap());
    assert_eq!(october(&conn).len(), 2);
    assert_eq!(
        get_event(&conn, &s.id).unwrap().sync_status,
        EventSyncStatus::PendingCreate
    );
    // Dalla prima occorrenza equivale a cancellare la serie (mai sincronizzata: sparisce).
    truncate_series(&conn, &s.id, "2026-10-05T10:00:00+02:00").unwrap();
    assert!(october(&conn).is_empty());
}

#[test]
fn deleting_a_synced_series_removes_its_exceptions() {
    let conn = setup();
    let s = monday_series(&conn, "RRULE:FREQ=WEEKLY");
    make_synced(&conn, &s.id, "remote-s", "e1");
    let f = fields(
        "Spostata",
        "2026-10-13T11:00:00+02:00",
        "2026-10-13T12:00:00+02:00",
        None,
    );
    let ex = update_occurrence(&conn, &s.id, "2026-10-12T10:00:00+02:00", &f, &[], &[]).unwrap();
    assert!(delete_event(&conn, &s.id).unwrap());
    assert_eq!(
        get_event(&conn, &s.id).unwrap().sync_status,
        EventSyncStatus::PendingDelete
    );
    assert!(get_event(&conn, &ex.event.id).is_err());
    assert!(october(&conn).is_empty());
}

#[test]
fn whole_series_edit_keeps_exceptions_unless_times_or_rule_change() {
    let conn = setup();
    // Serie legacy (0.1-0.2): la UI la riscrive con il prefisso RRULE: senza cambiarla.
    let s = monday_series(&conn, "FREQ=WEEKLY");
    let f = fields(
        "Spostata",
        "2026-10-13T11:00:00+02:00",
        "2026-10-13T12:00:00+02:00",
        None,
    );
    update_occurrence(&conn, &s.id, "2026-10-12T10:00:00+02:00", &f, &[], &[]).unwrap();

    let mut renamed = get_event(&conn, &s.id).unwrap();
    renamed.title = "Rinominata".into();
    renamed.recurrence_rule = Some("RRULE:FREQ=WEEKLY".into());
    update_event(&conn, &renamed, &[], &[]).unwrap();
    assert!(october(&conn).iter().any(|(_, t)| t == "Spostata"));

    let mut moved = get_event(&conn, &s.id).unwrap();
    moved.start = "2026-10-05T09:00:00+02:00".into();
    moved.end = "2026-10-05T10:00:00+02:00".into();
    update_event(&conn, &moved, &[], &[]).unwrap();
    let all = october(&conn);
    assert!(all.iter().all(|(_, t)| t == "Rinominata"));
    assert!(all.iter().any(|(s, _)| s == "2026-10-12T09:00:00+02:00"));
}

#[test]
fn event_appearance_is_validated_saved_and_kept_by_sync() {
    let mut conn = setup();
    let mut ev = new_event("Palestra");
    ev.color = Some("#33B679".into());
    ev.icon = Some("dumbbell".into());
    ev.pattern = Some("dots".into());
    let saved = insert_event(&conn, &ev, &[], &[]).unwrap().event;
    assert_eq!(
        (
            saved.color.as_deref(),
            saved.icon.as_deref(),
            saved.pattern.as_deref()
        ),
        (Some("#33B679"), Some("dumbbell"), Some("dots"))
    );

    for (color, icon, pattern) in [
        ("rosso", None, None),
        ("#33B679", Some("razzo"), None),
        ("#33B679", None, Some("onde")),
    ] {
        let mut bad = new_event("X");
        bad.color = Some(color.into());
        bad.icon = icon.map(Into::into);
        bad.pattern = pattern.map(Into::into);
        assert!(matches!(
            insert_event(&conn, &bad, &[], &[]),
            Err(AppError::InvalidInput(_))
        ));
    }

    // Il pull dal server aggiorna l'evento ma non tocca l'aspetto scelto in locale.
    make_synced(&conn, &saved.id, "r-palestra", "e1");
    let cal = get_calendar(&conn, "c1").unwrap();
    let remote = remote_event("r-palestra", "Palestra (spostata)", "e2");
    apply_sync_result(
        &mut conn,
        &cal,
        &SyncResult {
            full_snapshot: false,
            upserts: vec![remote],
            deletions: vec![],
            next_cursor: None,
            reconciled_series: vec![],
        },
    )
    .unwrap();
    let after = get_event(&conn, &saved.id).unwrap();
    assert_eq!(after.title, "Palestra (spostata)");
    assert_eq!(
        (after.color.as_deref(), after.icon.as_deref()),
        (Some("#33B679"), Some("dumbbell"))
    );

    set_calendar_color(&conn, "c1", "#8E24AA").unwrap();
    assert_eq!(get_calendar(&conn, "c1").unwrap().color, "#8E24AA");
    assert!(set_calendar_color(&conn, "c1", "viola").is_err());
}

// ---------------------------------------------------------------------------
// Spostamento tra calendari (ADR 020)
// ---------------------------------------------------------------------------

/// Calendario "Personale" dell'account locale e calendario di un account Microsoft.
fn move_setup() -> (Connection, String) {
    let conn = setup();
    let account = create_local_account(&conn, "PC", "Personale").unwrap();
    let personal: String = conn
        .query_row(
            "SELECT id FROM calendars WHERE account_id = ?1",
            [&account.id],
            |r| r.get(0),
        )
        .unwrap();
    conn.execute_batch(
        "INSERT INTO accounts (id, provider, name, email) VALUES ('m1', 'microsoft', 'M', 'm@x.it');
         INSERT INTO calendars (id, account_id, remote_id, name) VALUES ('ms', 'm1', 'rm', 'Outlook');
         INSERT INTO accounts (id, provider, name, email, server_url)
           VALUES ('d1', 'caldav', 'NAS', 'u', 'https://nas.example/dav/');
         INSERT INTO calendars (id, account_id, remote_id, name) VALUES ('dav', 'd1', 'rd', 'NAS');",
    )
    .unwrap();
    (conn, personal)
}

fn to_calendar(event: &Event, calendar: &str) -> NewEvent {
    let mut new = new_event(&event.title);
    new.calendar_id = calendar.into();
    new.start = event.start.clone();
    new.end = event.end.clone();
    new.recurrence_rule = event.recurrence_rule.clone();
    new
}

fn moved_to(conn: &Connection, id: &str) -> Option<String> {
    conn.query_row("SELECT moved_to FROM events WHERE id = ?1", [id], |r| {
        r.get(0)
    })
    .unwrap()
}

fn row_exists(conn: &Connection, id: &str) -> bool {
    conn.query_row("SELECT COUNT(*) FROM events WHERE id = ?1", [id], |r| {
        r.get::<_, i64>(0)
    })
    .unwrap()
        == 1
}

#[test]
fn move_local_to_remote_creates_pending_copy_and_removes_original() {
    let (conn, personal) = move_setup();
    let mut ev = new_event("Locale");
    ev.calendar_id = personal.clone();
    let original = insert_event(&conn, &ev, &[], &[]).unwrap().event;

    let (copy, needs_sync) =
        move_event(&conn, &original.id, &to_calendar(&original, "c1"), &[], &[]).unwrap();
    assert!(needs_sync);
    assert_eq!(copy.event.calendar_id, "c1");
    assert_eq!(copy.event.sync_status, EventSyncStatus::PendingCreate);
    assert!(copy.event.remote_id.is_none());
    assert!(!row_exists(&conn, &original.id));
}

#[test]
fn move_remote_to_local_keeps_original_pending_delete_linked_to_copy() {
    let (conn, personal) = move_setup();
    let original = create(&conn, "Remoto");
    make_synced(&conn, &original.id, "g1", "e1");

    let (copy, _) = move_event(
        &conn,
        &original.id,
        &to_calendar(&original, &personal),
        &[],
        &[],
    )
    .unwrap();
    assert_eq!(copy.event.sync_status, EventSyncStatus::Synced);
    assert_eq!(
        get_event(&conn, &original.id).unwrap().sync_status,
        EventSyncStatus::PendingDelete
    );
    assert_eq!(
        moved_to(&conn, &original.id).as_deref(),
        Some(copy.event.id.as_str())
    );
    // Copia locale: la delete remota dell'originale non aspetta nulla.
    assert!(!moved_copy_waiting(&conn, &original.id).unwrap());
}

#[test]
fn remote_delete_of_moved_original_waits_until_copy_is_on_server() {
    let (conn, _) = move_setup();
    let original = create(&conn, "Remoto");
    make_synced(&conn, &original.id, "g1", "e1");

    let (copy, _) =
        move_event(&conn, &original.id, &to_calendar(&original, "c2"), &[], &[]).unwrap();
    assert!(moved_copy_waiting(&conn, &original.id).unwrap());
    // Creazione della copia fallita: l'originale resta sul server.
    mark_event_error(
        &conn,
        &copy.event.id,
        EventSyncStatus::PendingCreate,
        "rejected",
    )
    .unwrap();
    assert!(moved_copy_waiting(&conn, &original.id).unwrap());
    // Copia creata: ora l'originale si puo' cancellare.
    make_synced(&conn, &copy.event.id, "g2", "e2");
    assert!(!moved_copy_waiting(&conn, &original.id).unwrap());
}

#[test]
fn move_of_event_never_pushed_drops_it_immediately() {
    let (conn, _) = move_setup();
    let original = create(&conn, "Mai inviato");
    let (copy, _) =
        move_event(&conn, &original.id, &to_calendar(&original, "c2"), &[], &[]).unwrap();
    assert!(!row_exists(&conn, &original.id));
    assert_eq!(copy.event.sync_status, EventSyncStatus::PendingCreate);
}

#[test]
fn move_applies_editor_changes_and_copies_children_and_fired_reminders() {
    let (conn, personal) = move_setup();
    let local_account: String = conn
        .query_row(
            "SELECT account_id FROM calendars WHERE id = ?1",
            [&personal],
            |r| r.get(0),
        )
        .unwrap();
    conn.execute(
        "INSERT INTO calendars (id, account_id, remote_id, name) VALUES ('p2', ?1, 'p2', 'Casa')",
        [&local_account],
    )
    .unwrap();
    let mut ev = new_event("Prima");
    ev.calendar_id = personal.clone();
    let original = insert_event(&conn, &ev, &[attendee("a@b.it")], &[reminder(10, "popup")])
        .unwrap()
        .event;
    conn.execute(
        "INSERT INTO fired_reminders (event_id, minutes_before, occurrence_ts, fired_at)
         VALUES (?1, 10, 1791360000, '2026-10-07T07:50:00Z')",
        [&original.id],
    )
    .unwrap();

    let mut edited = to_calendar(&original, "p2");
    edited.title = "Dopo".into();
    let (copy, needs_sync) = move_event(
        &conn,
        &original.id,
        &edited,
        &[attendee("a@b.it"), attendee("c@d.it")],
        &[reminder(10, "popup")],
    )
    .unwrap();
    assert!(!needs_sync);
    assert_eq!(copy.event.title, "Dopo");
    assert_eq!(copy.attendees.len(), 2);
    assert_eq!(copy.reminders.len(), 1);
    let fired: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM fired_reminders WHERE event_id = ?1",
            [&copy.event.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(fired, 1);
}

#[test]
fn move_series_keeps_live_exceptions_and_turns_deleted_ones_into_exdates() {
    let (conn, personal) = move_setup();
    let s = monday_series(&conn, "RRULE:FREQ=WEEKLY;COUNT=3");
    make_synced(&conn, &s.id, "gs", "es");
    let kept = update_occurrence(
        &conn,
        &s.id,
        "2026-10-12T10:00:00+02:00",
        &fields(
            "Spostata",
            "2026-10-13T11:00:00+02:00",
            "2026-10-13T12:00:00+02:00",
            None,
        ),
        &[],
        &[],
    )
    .unwrap()
    .event;
    make_synced(&conn, &kept.id, "gk", "ek");
    let gone = update_occurrence(
        &conn,
        &s.id,
        "2026-10-19T10:00:00+02:00",
        &fields(
            "Cancellata",
            "2026-10-19T10:00:00+02:00",
            "2026-10-19T11:00:00+02:00",
            None,
        ),
        &[],
        &[],
    )
    .unwrap()
    .event;
    make_synced(&conn, &gone.id, "gg", "eg");
    delete_event(&conn, &gone.id).unwrap();

    let (copy, _) = move_event(&conn, &s.id, &to_calendar(&s, &personal), &[], &[]).unwrap();
    assert_eq!(
        copy.event.recurrence_rule.as_deref(),
        Some("RRULE:FREQ=WEEKLY;COUNT=3\nEXDATE:20261019T080000Z")
    );
    let exceptions: Vec<(String, String)> = conn
        .prepare("SELECT title, calendar_id FROM events WHERE series_id = ?1")
        .unwrap()
        .query_map([&copy.event.id], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(exceptions, vec![("Spostata".to_string(), personal.clone())]);
    assert_eq!(
        october(&conn),
        vec![
            ("2026-10-05T10:00:00+02:00".into(), "Settimanale".into()),
            ("2026-10-13T11:00:00+02:00".into(), "Spostata".into()),
        ]
    );
}

#[test]
fn move_rejects_exceptions_same_calendar_and_read_only_target() {
    let (conn, _) = move_setup();
    let s = monday_series(&conn, "RRULE:FREQ=WEEKLY;COUNT=3");
    let ex = update_occurrence(
        &conn,
        &s.id,
        "2026-10-12T10:00:00+02:00",
        &fields(
            "Eccezione",
            "2026-10-12T10:00:00+02:00",
            "2026-10-12T11:00:00+02:00",
            None,
        ),
        &[],
        &[],
    )
    .unwrap()
    .event;
    let plain = create(&conn, "Singolo");
    conn.execute("UPDATE calendars SET read_only = 1 WHERE id = 'c2'", [])
        .unwrap();

    for (id, target) in [(&ex.id, "c2"), (&plain.id, "c1"), (&plain.id, "c2")] {
        let event = get_event(&conn, id).unwrap();
        assert!(matches!(
            move_event(&conn, id, &to_calendar(&event, target), &[], &[]),
            Err(AppError::InvalidInput(_))
        ));
    }
    assert!(row_exists(&conn, &plain.id));
}

#[test]
fn move_rejects_attendees_from_remote_or_to_microsoft_and_meet_links_to_google() {
    let (conn, personal) = move_setup();
    let remote = create(&conn, "Riunione");
    let mut local = new_event("Locale");
    local.calendar_id = personal.clone();
    let local = insert_event(&conn, &local, &[], &[]).unwrap().event;

    let rejected = |id: &str, new: &NewEvent, attendees: &[NewAttendee]| {
        matches!(
            move_event(&conn, id, new, attendees, &[]),
            Err(AppError::InvalidInput(_))
        )
    };
    // Partecipanti da un calendario remoto: l'organizzatore non e' noto.
    assert!(rejected(
        &remote.id,
        &to_calendar(&remote, &personal),
        &[attendee("a@b.it")]
    ));
    // Partecipanti verso Microsoft: Graph invierebbe gli inviti.
    assert!(rejected(
        &local.id,
        &to_calendar(&local, "ms"),
        &[attendee("a@b.it")]
    ));
    // Partecipanti verso CalDAV: l'adapter non li scrive (ADR 023), andrebbero persi.
    assert!(rejected(
        &local.id,
        &to_calendar(&local, "dav"),
        &[attendee("a@b.it")]
    ));
    // Link di videoconferenza verso Google: andrebbe perso.
    let mut with_link = to_calendar(&local, "c1");
    with_link.conference_url = Some("https://zoom.us/j/1".into());
    assert!(rejected(&local.id, &with_link, &[]));
    // Partecipanti da locale a Google: ammesso (sendUpdates=none).
    assert!(move_event(
        &conn,
        &local.id,
        &to_calendar(&local, "c1"),
        &[attendee("a@b.it")],
        &[]
    )
    .is_ok());
}

#[test]
fn move_to_microsoft_rejects_rules_graph_cannot_express() {
    let (conn, personal) = move_setup();
    let mut ev = new_event("Ogni ora");
    ev.calendar_id = personal;
    ev.recurrence_rule = Some("RRULE:FREQ=HOURLY;COUNT=3".into());
    let original = insert_event(&conn, &ev, &[], &[]).unwrap().event;
    assert!(matches!(
        move_event(&conn, &original.id, &to_calendar(&original, "ms"), &[], &[]),
        Err(AppError::InvalidInput(_))
    ));
    assert!(row_exists(&conn, &original.id));
}

#[test]
fn series_with_date_or_local_until_expand() {
    let conn = setup();
    // Serie all-day di Google con UNTIL a sola data, rifiutato cosi' com'e' dal crate rrule.
    let mut yearly = new_event("Compleanno");
    yearly.start = "2015-02-02".into();
    yearly.end = "2015-02-03".into();
    yearly.all_day = true;
    yearly.recurrence_rule = Some("RRULE:FREQ=YEARLY;WKST=MO;UNTIL=20160201".into());
    insert_event(&conn, &yearly, &[], &[]).unwrap();
    assert_eq!(
        starts(&range(
            &conn,
            "2015-01-01T00:00:00+01:00",
            "2017-01-01T00:00:00+01:00"
        )),
        vec!["2015-02-02"]
    );

    // Serie a orario con UNTIL in ora locale, a cavallo dell'ora legale: UNTIL incluso.
    let mut daily = new_event("Giornaliero");
    daily.start = "2026-03-27T09:00:00+01:00".into();
    daily.end = "2026-03-27T10:00:00+01:00".into();
    daily.recurrence_rule = Some("RRULE:FREQ=DAILY;UNTIL=20260330T090000".into());
    insert_event(&conn, &daily, &[], &[]).unwrap();
    assert_eq!(
        starts(&range(
            &conn,
            "2026-03-26T00:00:00+01:00",
            "2026-04-05T00:00:00+02:00"
        )),
        vec![
            "2026-03-27T09:00:00+01:00",
            "2026-03-28T09:00:00+01:00",
            "2026-03-29T09:00:00+02:00",
            "2026-03-30T09:00:00+02:00",
        ]
    );
}

// ---------------------------------------------------------------------------
// Modifiche rifiutate dal server (ADR 021)
// ---------------------------------------------------------------------------

fn failed_op(conn: &Connection, id: &str) -> Option<String> {
    conn.query_row("SELECT failed_op FROM events WHERE id = ?1", [id], |r| {
        r.get(0)
    })
    .unwrap()
}

#[test]
fn rejected_change_keeps_operation_and_reason_until_retried() {
    let conn = setup();
    let ev = create(&conn, "Riunione");
    make_synced(&conn, &ev.id, "g1", "e1");
    let mut edited = get_event(&conn, &ev.id).unwrap();
    edited.title = "Spostata".into();
    update_event(&conn, &edited, &[], &[]).unwrap();

    mark_event_error(
        &conn,
        &ev.id,
        EventSyncStatus::PendingUpdate,
        "provider error: google 403 Forbidden forbiddenForNonOrganizer",
    )
    .unwrap();
    let detail = get_event_detail(&conn, &ev.id).unwrap();
    assert_eq!(detail.event.sync_status, EventSyncStatus::Error);
    assert_eq!(
        detail.sync_error.as_deref(),
        Some("provider error: google 403 Forbidden forbiddenForNonOrganizer")
    );
    assert_eq!(failed_events(&conn).unwrap().len(), 1);

    assert_eq!(retry_failed(&conn, Some(&ev.id)).unwrap(), 1);
    let retried = get_event_detail(&conn, &ev.id).unwrap();
    assert_eq!(retried.event.sync_status, EventSyncStatus::PendingUpdate);
    assert!(retried.sync_error.is_none());
    assert!(failed_op(&conn, &ev.id).is_none());
}

#[test]
fn retry_infers_operation_of_rows_failed_before_the_migration() {
    let conn = setup();
    let never_pushed = create(&conn, "Mai inviato");
    let pushed = create(&conn, "Inviato");
    make_synced(&conn, &pushed.id, "g1", "e1");
    conn.execute("UPDATE events SET sync_status = 'error'", [])
        .unwrap();

    assert_eq!(retry_failed(&conn, None).unwrap(), 2);
    assert_eq!(
        get_event(&conn, &never_pushed.id).unwrap().sync_status,
        EventSyncStatus::PendingCreate
    );
    assert_eq!(
        get_event(&conn, &pushed.id).unwrap().sync_status,
        EventSyncStatus::PendingUpdate
    );
}

#[test]
fn discarding_a_rejected_edit_refetches_the_calendar_from_the_server() {
    let conn = setup();
    let ev = create(&conn, "Riunione");
    make_synced(&conn, &ev.id, "g1", "e1");
    set_cursor(&conn, "a1", Some("c1"), Some("cur-1")).unwrap();
    mark_event_error(&conn, &ev.id, EventSyncStatus::PendingUpdate, "rejected").unwrap();

    discard_failed(&conn, &ev.id).unwrap();
    let event = get_event(&conn, &ev.id).unwrap();
    assert_eq!(event.sync_status, EventSyncStatus::Synced);
    assert!(event.etag.is_none());
    assert!(get_cursor(&conn, "a1", Some("c1")).unwrap().is_none());
}

#[test]
fn discarding_a_rejected_moved_copy_restores_the_original() {
    let (conn, _) = move_setup();
    let original = create(&conn, "Remoto");
    make_synced(&conn, &original.id, "g1", "e1");
    let (copy, _) =
        move_event(&conn, &original.id, &to_calendar(&original, "c2"), &[], &[]).unwrap();
    mark_event_error(
        &conn,
        &copy.event.id,
        EventSyncStatus::PendingCreate,
        "rejected",
    )
    .unwrap();

    discard_failed(&conn, &copy.event.id).unwrap();
    assert!(!row_exists(&conn, &copy.event.id));
    let restored = get_event(&conn, &original.id).unwrap();
    assert_eq!(restored.sync_status, EventSyncStatus::Synced);
    assert!(moved_to(&conn, &original.id).is_none());
    // Nessuna delete in attesa: l'originale resta sul server.
    assert!(pending_events(&conn, "c1").unwrap().is_empty());
}

#[test]
fn server_change_over_a_rejected_edit_is_kept_as_conflict() {
    let mut conn = setup();
    let cal = get_calendar(&conn, "c1").unwrap();
    let ev = create(&conn, "Locale");
    make_synced(&conn, &ev.id, "r-1", "e1");
    mark_event_error(&conn, &ev.id, EventSyncStatus::PendingUpdate, "rejected").unwrap();

    let result = SyncResult {
        full_snapshot: false,
        upserts: vec![remote_event("r-1", "Dal server", "e2")],
        deletions: vec![],
        next_cursor: Some("cur-2".into()),
        reconciled_series: vec![],
    };
    let stats = apply_sync_result(&mut conn, &cal, &result).unwrap();
    assert_eq!(stats.conflicts, 1);
    let event = get_event(&conn, &ev.id).unwrap();
    assert_eq!(
        (event.title.as_str(), event.sync_status),
        ("Dal server", EventSyncStatus::Synced)
    );
    assert!(failed_op(&conn, &ev.id).is_none());
}

#[test]
fn language_setting_and_resolved_language() {
    let conn = setup();
    assert_eq!(get_settings(&conn).unwrap().language, "system");

    let bad = Settings {
        language: "pt".into(),
        ..Settings::default()
    };
    assert!(matches!(
        set_settings(&conn, &bad),
        Err(AppError::InvalidInput(_))
    ));
    assert_eq!(get_settings(&conn).unwrap().language, "system");

    assert_eq!(get_resolved_language(&conn).unwrap(), None);
    assert!(set_resolved_language(&conn, "system").is_err());
    assert!(set_resolved_language(&conn, "pt").is_err());
    set_resolved_language(&conn, "de").unwrap();
    assert_eq!(get_resolved_language(&conn).unwrap().as_deref(), Some("de"));
}

#[test]
fn invalid_stored_time_format_reads_as_system() {
    let conn = setup();
    conn.execute(
        "INSERT INTO app_settings (key, value) VALUES ('time_format', '13h')",
        [],
    )
    .unwrap();
    assert_eq!(get_settings(&conn).unwrap().time_format, "system");
}

#[test]
fn invalid_stored_default_reminder_reads_as_none_and_keeps_the_rest() {
    let conn = setup();
    conn.execute(
        "INSERT INTO app_settings (key, value)
         VALUES ('default_reminder', '7'), ('default_duration', '30')",
        [],
    )
    .unwrap();
    let settings = get_settings(&conn).unwrap();
    assert_eq!(settings.default_reminder, None);
    assert_eq!(settings.default_duration, 30);
}

// ---------------------------------------------------------------------------
// CalDAV (ADR 023): identita dell'account, full_snapshot, ETag condivisa
// ---------------------------------------------------------------------------

const DAV_A: &str = "https://dav.example.org/dav/";
const DAV_B: &str = "https://nas.example.net/dav/";

fn caldav_setup() -> (Connection, crate::models::Calendar) {
    let conn = setup();
    let account = upsert_caldav_account(&conn, "Dav", "user", DAV_A, "").unwrap();
    conn.execute(
        "INSERT INTO calendars (id, account_id, remote_id, name) VALUES ('dc1', ?1, 'https://dav.example.org/dav/cal/', 'Dav')",
        [&account.id],
    )
    .unwrap();
    let cal = get_calendar(&conn, "dc1").unwrap();
    (conn, cal)
}

fn snapshot(upserts: Vec<RemoteEvent>, full: bool) -> SyncResult {
    SyncResult {
        full_snapshot: full,
        upserts,
        deletions: vec![],
        next_cursor: Some("tok".into()),
        reconciled_series: vec![],
    }
}

fn status_of(conn: &Connection, calendar_id: &str, remote_id: &str) -> Option<EventSyncStatus> {
    conn.query_row(
        "SELECT sync_status FROM events WHERE calendar_id = ?1 AND remote_id = ?2",
        rusqlite::params![calendar_id, remote_id],
        |r| r.get(0),
    )
    .ok()
}

fn id_by_remote(conn: &Connection, remote_id: &str) -> String {
    conn.query_row(
        "SELECT id FROM events WHERE remote_id = ?1",
        [remote_id],
        |r| r.get(0),
    )
    .unwrap()
}

fn etag_of(conn: &Connection, id: &str) -> Option<String> {
    conn.query_row("SELECT etag FROM events WHERE id = ?1", [id], |r| r.get(0))
        .unwrap()
}

fn series_pair(etag: &str) -> (RemoteEvent, RemoteEvent) {
    let mut master = remote_event("/cal/s.ics", "Serie", etag);
    master.recurrence_rule = Some("FREQ=WEEKLY".into());
    let mut exc = remote_event("/cal/s.ics#20261007T080000Z", "Eccezione", etag);
    exc.series_remote_id = Some("/cal/s.ics".into());
    exc.original_start = Some("2026-10-07T10:00:00+02:00".into());
    (master, exc)
}

#[test]
fn caldav_identity_is_server_url_plus_exact_username() {
    let conn = setup();
    let a = upsert_caldav_account(&conn, "Dav A", "user", DAV_A, "").unwrap();
    let b = upsert_caldav_account(&conn, "Dav B", "user", DAV_B, "").unwrap();
    assert_ne!(a.id, b.id, "stesso utente su due server = due account");
    assert_eq!(a.server_url.as_deref(), Some(DAV_A));
    assert_eq!(a.provider, ProviderKind::Caldav);

    let again = upsert_caldav_account(&conn, "Nuovo nome", "user", DAV_A, "ref").unwrap();
    assert_eq!(again.id, a.id, "stesso server + utente = stesso account");
    assert_eq!(again.name, "Nuovo nome");

    // Il nome utente e esatto, non case-insensitive.
    let upper = upsert_caldav_account(&conn, "Dav", "User", DAV_A, "").unwrap();
    assert_ne!(upper.id, a.id);
    assert_eq!(
        find_caldav_account(&conn, DAV_A, "user")
            .unwrap()
            .unwrap()
            .id,
        a.id
    );
    assert!(find_caldav_account(&conn, DAV_A, "other")
        .unwrap()
        .is_none());

    // La via generica non vale per CalDAV; Google resta case-insensitive.
    assert!(upsert_external_account(&conn, ProviderKind::Caldav, "x", "user", "").is_err());
    let g1 = upsert_external_account(&conn, ProviderKind::Google, "G", "Me@x.it", "").unwrap();
    let g2 = upsert_external_account(&conn, ProviderKind::Google, "G", "me@x.it", "").unwrap();
    assert_eq!(g1.id, g2.id);
    assert_eq!(g1.server_url, None);
}

#[test]
fn full_snapshot_removes_missing_synced_keeps_pending_create_conflicts_pending_update() {
    let (mut conn, cal) = caldav_setup();
    let first = snapshot(
        vec![
            remote_event("/cal/a.ics", "A", "e1"),
            remote_event("/cal/b.ics", "B", "e1"),
            remote_event("/cal/c.ics", "C", "e1"),
        ],
        true,
    );
    apply_sync_result(&mut conn, &cal, &first).unwrap();

    // b: modifica locale pending; nuovo evento locale mai inviato.
    let b_id = id_by_remote(&conn, "/cal/b.ics");
    conn.execute(
        "UPDATE events SET sync_status = 'pending_update', title = 'B locale' WHERE id = ?1",
        [&b_id],
    )
    .unwrap();
    let mut local = new_event("Locale");
    local.calendar_id = "dc1".into();
    let created = insert_event(&conn, &local, &[], &[]).unwrap().event;

    // Il server ora ha solo "a": b e c sono spariti.
    let second = snapshot(vec![remote_event("/cal/a.ics", "A", "e1")], true);
    let stats = apply_sync_result(&mut conn, &cal, &second).unwrap();
    assert_eq!(stats.deleted, 2);
    assert_eq!(stats.conflicts, 1);
    assert_eq!(
        status_of(&conn, "dc1", "/cal/a.ics"),
        Some(EventSyncStatus::Synced)
    );
    assert_eq!(status_of(&conn, "dc1", "/cal/b.ics"), None);
    assert_eq!(status_of(&conn, "dc1", "/cal/c.ics"), None);
    assert_eq!(
        get_event(&conn, &created.id).unwrap().sync_status,
        EventSyncStatus::PendingCreate
    );
    let reason: String = conn
        .query_row(
            "SELECT reason FROM event_conflicts WHERE event_id = ?1",
            [&b_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(reason, "remote_deleted");
}

#[test]
fn full_snapshot_keeps_present_exceptions_and_drops_missing_ones() {
    let (mut conn, cal) = caldav_setup();
    let (master, exc) = series_pair("e1");
    apply_sync_result(
        &mut conn,
        &cal,
        &snapshot(vec![master.clone(), exc.clone()], true),
    )
    .unwrap();
    // Stesso snapshot: nulla viene cancellato.
    let stats = apply_sync_result(&mut conn, &cal, &snapshot(vec![master, exc], true)).unwrap();
    assert_eq!(stats.deleted, 0);

    // Resta la serie, l'eccezione sparisce: si cancella solo quella.
    let (master, _) = series_pair("e2");
    let stats = apply_sync_result(&mut conn, &cal, &snapshot(vec![master], true)).unwrap();
    assert_eq!(stats.deleted, 1);
    assert!(status_of(&conn, "dc1", "/cal/s.ics").is_some());
    assert!(status_of(&conn, "dc1", "/cal/s.ics#20261007T080000Z").is_none());
}

#[test]
fn non_snapshot_result_deletes_nothing_extra() {
    let mut conn = setup();
    let cal = get_calendar(&conn, "c1").unwrap();
    apply_sync_result(
        &mut conn,
        &cal,
        &snapshot(
            vec![
                remote_event("g-1", "Uno", "e1"),
                remote_event("g-2", "Due", "e1"),
            ],
            false,
        ),
    )
    .unwrap();
    let stats = apply_sync_result(
        &mut conn,
        &cal,
        &snapshot(vec![remote_event("g-1", "Uno", "e2")], false),
    )
    .unwrap();
    assert_eq!(stats.deleted, 0);
    assert!(status_of(&conn, "c1", "g-2").is_some());
}

#[test]
fn caldav_push_propagates_etag_to_sibling_rows_of_the_same_resource_only() {
    let (mut conn, cal) = caldav_setup();
    let (master, exc) = series_pair("e1");
    let other = remote_event("/cal/s.ics2.ics", "Altra risorsa", "e9");
    apply_sync_result(&mut conn, &cal, &snapshot(vec![master, exc, other], true)).unwrap();

    let master_id = id_by_remote(&conn, "/cal/s.ics");
    let exc_id = id_by_remote(&conn, "/cal/s.ics#20261007T080000Z");
    conn.execute(
        "UPDATE events SET sync_status = 'pending_update', title = 'Eccezione locale' WHERE id = ?1",
        [&exc_id],
    )
    .unwrap();
    conn.execute(
        "UPDATE events SET sync_status = 'pending_update', local_updated_at = 't1' WHERE id = ?1",
        [&master_id],
    )
    .unwrap();

    mark_pushed(
        &conn,
        &master_id,
        Some("t1"),
        &RemoteEventRef {
            remote_id: "/cal/s.ics".into(),
            etag: Some("e2".into()),
            remote_updated_at: None,
        },
    )
    .unwrap();
    assert_eq!(etag_of(&conn, &exc_id).as_deref(), Some("e2"));
    assert_eq!(
        etag_of(&conn, &id_by_remote(&conn, "/cal/s.ics2.ics")).as_deref(),
        Some("e9"),
        "una risorsa con href che inizia allo stesso modo non va toccata"
    );
    assert_eq!(
        get_event(&conn, &exc_id).unwrap().sync_status,
        EventSyncStatus::PendingUpdate
    );

    // Il pull successivo vede l'ETag nuova: la sorella pending non genera conflitto.
    let (master_remote, exc_remote) = series_pair("e2");
    let stats = apply_sync_result(
        &mut conn,
        &cal,
        &snapshot(
            vec![
                master_remote,
                exc_remote,
                remote_event("/cal/s.ics2.ics", "Altra risorsa", "e9"),
            ],
            true,
        ),
    )
    .unwrap();
    assert_eq!(stats.conflicts, 0);
    let kept = get_event(&conn, &exc_id).unwrap();
    assert_eq!(kept.sync_status, EventSyncStatus::PendingUpdate);
    assert_eq!(kept.title, "Eccezione locale");
}

#[test]
fn caldav_pending_row_with_same_content_and_new_etag_is_not_a_conflict() {
    let (mut conn, cal) = caldav_setup();
    apply_sync_result(
        &mut conn,
        &cal,
        &snapshot(vec![remote_event("/cal/a.ics", "A", "e1")], true),
    )
    .unwrap();
    conn.execute(
        "UPDATE events SET sync_status = 'pending_update' WHERE remote_id = '/cal/a.ics'",
        [],
    )
    .unwrap();
    // ETag cambiata sul server, contenuto identico a quello locale.
    let stats = apply_sync_result(
        &mut conn,
        &cal,
        &snapshot(vec![remote_event("/cal/a.ics", "A", "e2")], false),
    )
    .unwrap();
    assert_eq!(stats.conflicts, 0);
    assert_eq!(
        status_of(&conn, "dc1", "/cal/a.ics"),
        Some(EventSyncStatus::PendingUpdate)
    );

    // Contenuto diverso: vale ancora server wins con conflitto registrato.
    let stats = apply_sync_result(
        &mut conn,
        &cal,
        &snapshot(vec![remote_event("/cal/a.ics", "A remoto", "e3")], false),
    )
    .unwrap();
    assert_eq!(stats.conflicts, 1);
}

#[test]
fn etag_propagation_does_not_touch_google_siblings() {
    let conn = setup();
    let e1 = create(&conn, "Uno");
    let e2 = create(&conn, "Due");
    make_synced(&conn, &e1.id, "g-1", "x1");
    make_synced(&conn, &e2.id, "g-1#abc", "x1");
    mark_pushed(
        &conn,
        &e1.id,
        e1.local_updated_at.as_deref(),
        &RemoteEventRef {
            remote_id: "g-1".into(),
            etag: Some("x2".into()),
            remote_updated_at: None,
        },
    )
    .unwrap();
    assert_eq!(etag_of(&conn, &e2.id).as_deref(), Some("x1"));
}
