//! Native engine contract: InspCal's reviewed public goldens, malformed input,
//! admission and the soft wait budget. The admission permit is process-wide,
//! so every test here takes `SERIAL` first.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use md_inspcal::{run_job, try_admit, EngineError};

static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> std::sync::MutexGuard<'static, ()> {
    SERIAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[test]
fn admission_refuses_a_second_conversion_until_the_first_ends() {
    let _serial = serial();
    let first = try_admit().expect("first admission");
    assert_eq!(try_admit().unwrap_err(), EngineError::Busy);
    drop(first);
    drop(try_admit().expect("admitted again once released"));
}

#[test]
fn a_timed_out_job_keeps_the_permit_and_its_result_is_discarded() {
    let _serial = serial();
    let finished = Arc::new(AtomicBool::new(false));
    let flag = finished.clone();
    let permit = try_admit().unwrap();
    let started = Instant::now();
    let outcome = run_job(permit, Duration::from_millis(50), move |_permit| {
        std::thread::sleep(Duration::from_millis(400));
        flag.store(true, Ordering::SeqCst);
        "late result"
    });
    assert_eq!(outcome.unwrap_err(), EngineError::Timeout);
    assert!(
        started.elapsed() < Duration::from_millis(300),
        "waiting stopped at the budget"
    );
    assert_eq!(
        try_admit().unwrap_err(),
        EngineError::Busy,
        "the running job still holds the permit"
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Ok(permit) = try_admit() {
            assert!(
                finished.load(Ordering::SeqCst),
                "released only after the job ended"
            );
            drop(permit);
            break;
        }
        assert!(Instant::now() < deadline, "permit never released");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_panicking_job_releases_the_permit() {
    let _serial = serial();
    let outcome: Result<(), _> = run_job(try_admit().unwrap(), Duration::from_secs(5), |_| {
        panic!("engine bug")
    });
    assert_eq!(outcome.unwrap_err(), EngineError::Internal);
    drop(try_admit().expect("released before the caller is answered"));
}

#[test]
fn a_finished_job_has_released_the_permit_when_its_result_arrives() {
    let _serial = serial();
    for _ in 0..200 {
        let value = run_job(try_admit().unwrap(), Duration::from_secs(5), |_| 7).unwrap();
        assert_eq!(value, 7);
        drop(try_admit().expect("no window where the answer precedes the release"));
    }
}

#[cfg(not(target_os = "macos"))]
#[test]
fn the_engine_is_unavailable_without_pdfium() {
    assert_eq!(md_inspcal::engine().err(), Some(EngineError::Unavailable));
}

#[cfg(target_os = "macos")]
mod native {
    use super::*;
    use base64::Engine as _;
    use md_inspcal::Upload;
    use serde_json::{json, Value};
    use sha2::{Digest, Sha256};
    use std::path::{Path, PathBuf};

    fn vendored(relative: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../vendor/inspcal")
            .join(relative)
    }

    fn upload(name: &str, bytes: Vec<u8>) -> Upload {
        Upload {
            name: Some(name.into()),
            content_type: Some("application/pdf".into()),
            bytes,
        }
    }

    fn convert(fields: Value, uploads: Vec<Upload>) -> Value {
        let engine = md_inspcal::engine().expect("PDFium");
        let permit = try_admit().expect("admitted");
        engine
            .convert(&permit, &fields, &uploads, 1_788_000_000)
            .expect("engine answer")
    }

    fn calendar_hash(answer: &Value) -> String {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(
                answer["body"]["download"]["base64"]
                    .as_str()
                    .expect("download"),
            )
            .unwrap();
        Sha256::digest(bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    #[test]
    fn public_fixtures_match_inspcals_reviewed_goldens() {
        let _serial = serial();
        let contracts: Value = serde_json::from_slice(
            &std::fs::read(vendored("tests/golden/public/contracts.json")).unwrap(),
        )
        .unwrap();
        let mut names: Vec<String> = std::fs::read_dir(vendored("tests/fixtures/public"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".pdf"))
            .collect();
        names.sort();
        assert!(names.len() >= 7, "public fixtures missing");
        let mut cases = 0;
        for name in &names {
            let bytes = std::fs::read(vendored(&format!("tests/fixtures/public/{name}"))).unwrap();
            for cohort in ["ALL", "FI", "CIL", "OFF"] {
                let contract = &contracts["fixtures"][name][cohort];
                let answer = convert(
                    json!({"cohort": cohort, "alarm": "15", "prefix": "INSP "}),
                    vec![upload(name, bytes.clone())],
                );
                assert_eq!(
                    answer["status"], contract["status"],
                    "{name}/{cohort} status"
                );
                let uids: Vec<&Value> = answer["body"]["timetable"]["events"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|event| &event["uid"])
                    .collect();
                let expected: Vec<&Value> = contract["event_uids"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .collect();
                assert_eq!(uids, expected, "{name}/{cohort} UIDs");
                if let Some(hash) = contract["calendar_sha256"].as_str() {
                    assert_eq!(calendar_hash(&answer), hash, "{name}/{cohort} calendar");
                }
                if cohort == "ALL" {
                    let golden = vendored(&format!(
                        "tests/golden/public/{}",
                        name.replace(".pdf", ".json")
                    ));
                    let mut expected: Value =
                        serde_json::from_slice(&std::fs::read(golden).unwrap()).unwrap();
                    let actual = &answer["body"]["parsed"][0]["timetable"];
                    expected["source"]
                        .as_object_mut()
                        .unwrap()
                        .remove("parsed_at");
                    for (key, value) in expected.as_object().unwrap() {
                        let mut actual = actual[key].clone();
                        if key == "source" {
                            actual.as_object_mut().unwrap().remove("parsed_at");
                        }
                        assert_eq!(&actual, value, "{name} pivot {key}");
                    }
                }
                cases += 1;
            }
        }
        assert_eq!(cases, names.len() * 4);
    }

    #[test]
    fn a_choice_edit_reuses_the_parsed_pivot_without_reading_the_pdf() {
        let _serial = serial();
        let name = "Edt du 26.10.2026 au 30.10.2026.pdf";
        let bytes = std::fs::read(vendored(&format!("tests/fixtures/public/{name}"))).unwrap();
        let first = convert(json!({"cohort": "ALL"}), vec![upload(name, bytes)]);
        assert_eq!(first["status"], 200);
        let parsed = first["body"]["parsed"].to_string();
        let again = convert(json!({"cohort": "ALL", "timetables": parsed}), vec![]);
        assert_eq!(again["status"], 200);
        assert_eq!(
            again["body"]["timetable"]["events"],
            first["body"]["timetable"]["events"]
        );
    }

    #[test]
    fn malformed_input_is_refused_without_crashing() {
        let _serial = serial();
        let real = std::fs::read(vendored(
            "tests/fixtures/public/Edt du 09.11.2026 au 13.11.2026.pdf",
        ))
        .unwrap();
        let mut noise = Vec::with_capacity(64 * 1024);
        let mut state = 0x9e37_79b9_u32;
        for _ in 0..noise.capacity() {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            noise.push(state as u8);
        }
        let mut header_then_noise = b"%PDF-1.7\n".to_vec();
        header_then_noise.extend_from_slice(&noise);
        let cases: Vec<(&str, Vec<u8>)> = vec![
            ("empty", Vec::new()),
            ("noise", noise),
            ("header then noise", header_then_noise),
            ("truncated", real[..real.len() / 2].to_vec()),
            (
                "html login page",
                b"<!doctype html><title>Login</title>".to_vec(),
            ),
            ("over the limit", vec![b'%'; md_inspcal::MAX_PDF_BYTES + 1]),
        ];
        for (label, bytes) in cases {
            let answer = convert(
                json!({"cohort": "FI"}),
                vec![upload("Edt du 09.11.2026 au 13.11.2026.pdf", bytes)],
            );
            assert_ne!(answer["status"], 200, "{label} must not convert");
            assert!(
                answer["body"]["download"].is_null(),
                "{label} must produce no calendar"
            );
        }
    }

    #[test]
    fn the_real_engine_runs_inside_the_job_runner() {
        let _serial = serial();
        let bytes = std::fs::read(vendored(
            "tests/fixtures/public/Edt du 02.11.2026 au 06.11.2026.pdf",
        ))
        .unwrap();
        let engine = md_inspcal::engine().unwrap();
        let answer = run_job(
            try_admit().unwrap(),
            md_inspcal::DEFAULT_WAIT,
            move |permit| {
                engine.convert(
                    permit,
                    &json!({"cohort": "FI"}),
                    &[upload("Edt du 02.11.2026 au 06.11.2026.pdf", bytes)],
                    0,
                )
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(answer["status"], 200);
        drop(try_admit().expect("released with the answer"));
    }

    #[test]
    fn the_packaged_self_check_passes() {
        let _serial = serial();
        let report = md_inspcal::smoke().expect("smoke");
        assert!(report.events > 0);
    }

    fn typed(
        options: &md_inspcal::request::Options,
        choices: &md_inspcal::request::Choices,
        parsed: Option<&Value>,
        pdf: Option<&str>,
    ) -> md_inspcal::request::Answer {
        let fields = md_inspcal::request::fields(options, choices, parsed, &[]).unwrap();
        let uploads = pdf
            .map(|name| {
                vec![upload(
                    name,
                    std::fs::read(vendored(&format!("tests/fixtures/public/{name}"))).unwrap(),
                )]
            })
            .unwrap_or_default();
        md_inspcal::request::answer(&convert(fields, uploads)).unwrap()
    }

    #[test]
    fn doubtful_sessions_are_told_apart_and_hours_can_be_filled_in() {
        use md_inspcal::request::{reading_notes, review_questions, Choices, Options, TimeChoice};
        use md_inspcal::week::sessions;
        let _serial = serial();
        let options = Options::default();
        let first = typed(
            &options,
            &Choices::default(),
            None,
            Some("Edt du 11.01.2027 au 15.01.2027 illisible.pdf"),
        );
        let projected = sessions(&first.selected, first.calendar.as_deref()).unwrap();
        let named = |title: &str| projected.iter().find(|s| s.title == title).unwrap();
        let hours = named("Conférence illisible");
        let doubt = hours.doubt.as_ref().unwrap();
        assert!(doubt.hours && !doubt.day && hours.tentative);
        assert!(doubt.printed_row.as_ref().unwrap().contains("17h3O"));
        let day = named("Séminaire sans date");
        assert!(day.doubt.as_ref().is_some_and(|d| d.day && !d.hours));
        // A session read without trouble is stored exactly as before.
        let sure = named("Bilan exemple");
        assert!(sure.doubt.is_none());
        assert!(!serde_json::to_string(sure).unwrap().contains("doubt"));

        let notes = reading_notes(&first.selected);
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0]["code"], "UNREAD_TEXT");
        assert_eq!(notes[0]["page"], 1);
        assert!(notes[0]["quote"].as_str().unwrap().starts_with("14/01"));

        assert!(review_questions(&first)["times"]
            .as_array()
            .unwrap()
            .iter()
            .any(|q| q["uid"] == json!(hours.uid)));
        let mut filled = Choices::default();
        filled.times.insert(
            hours.uid.clone(),
            TimeChoice {
                start: "14:00".into(),
                end: "17:30".into(),
            },
        );
        let again = typed(&options, &filled, Some(&first.parsed), None);
        let again = sessions(&again.selected, again.calendar.as_deref()).unwrap();
        let settled = again.iter().find(|s| s.uid == hours.uid).unwrap();
        assert_eq!(settled.end.as_deref(), Some("17:30"));
        assert!(settled.doubt.is_none() && !settled.tentative);
    }

    #[test]
    fn typed_pipeline_projects_sessions_and_round_trips_participation() {
        use md_inspcal::request::{Choices, Options};
        use md_inspcal::week::{sessions, week_key};
        let _serial = serial();
        let options = Options::default();
        let first = typed(
            &options,
            &Choices::default(),
            None,
            Some("Edt du 02.11.2026 au 06.11.2026.pdf"),
        );
        let projected = sessions(&first.selected, first.calendar.as_deref()).unwrap();
        assert!(!projected.is_empty());
        let questions = md_inspcal::request::review_questions(&first);
        let optional = questions["participation"][0]["uid"]
            .as_str()
            .unwrap()
            .to_owned();
        let tentative: Vec<_> = projected
            .iter()
            .filter(|s| s.tentative)
            .map(|s| s.uid.clone())
            .collect();
        assert!(
            tentative.contains(&optional),
            "unanswered optional session is tentative"
        );
        assert!(projected
            .iter()
            .all(|s| s.start.is_none() || s.start_at.is_some()));
        assert!(
            !questions.to_string().contains("https://"),
            "no URLs reach the shell"
        );

        let mut declined = Choices::default();
        declined
            .groups
            .insert(optional.clone(), "__exclude__".into());
        let without = typed(&options, &declined, Some(&first.parsed), None);
        let without = sessions(&without.selected, without.calendar.as_deref()).unwrap();
        assert!(!without.iter().any(|s| s.uid == optional));
        let mut joined = Choices::default();
        joined.groups.insert(optional.clone(), String::new());
        let with = typed(&options, &joined, Some(&first.parsed), None);
        let with = sessions(&with.selected, with.calendar.as_deref()).unwrap();
        assert!(
            with.iter().any(|s| s.uid == optional && !s.tentative),
            "joining confirms it"
        );

        // A corrected PDF of the same week has the same identity.
        let original = typed(
            &options,
            &Choices::default(),
            None,
            Some("Edt du 07.09.2026 au 11.09.2026.pdf"),
        );
        let corrected = typed(
            &options,
            &Choices::default(),
            None,
            Some("Edt du 07.09.2026 au 11.09.2026 corrige.pdf"),
        );
        assert_eq!(
            week_key(&original.selected).unwrap(),
            week_key(&corrected.selected).unwrap()
        );
        assert_ne!(
            week_key(&original.selected).unwrap(),
            week_key(&first.selected).unwrap()
        );
    }

    #[test]
    fn rotation_workshops_share_one_choice_without_a_repeat_key() {
        use md_inspcal::request::{Choices, Options};
        let _serial = serial();
        let keyed = |name: &str| {
            let answer = typed(&Options::default(), &Choices::default(), None, Some(name));
            let questions = md_inspcal::request::review_questions(&answer);
            questions["groups"]
                .as_array()
                .unwrap()
                .iter()
                .map(|group| group["repeatKey"].is_string())
                .collect::<Vec<_>>()
        };
        let rotation = keyed("Edt du 26.10.2026 au 30.10.2026 rotation.pdf");
        assert_eq!(rotation.len(), 4);
        assert!(rotation.iter().all(|keyed| !keyed));
        let ordinary = keyed("Edt du 26.10.2026 au 30.10.2026.pdf");
        assert!(!ordinary.is_empty() && ordinary.iter().all(|keyed| *keyed));
    }

    #[test]
    fn a_repeated_group_session_shares_its_key_and_one_answer_selects_both() {
        use md_inspcal::request::{Choices, Options};
        use md_inspcal::week::sessions;
        let _serial = serial();
        let options = Options::default();
        let first = typed(
            &options,
            &Choices::default(),
            None,
            Some("Edt du 07.09.2026 au 11.09.2026.pdf"),
        );
        // Repeat the workshop on the next day, as a real week does.
        let mut parsed = first.parsed.clone();
        let events = parsed[0]["timetable"]["events"].as_array_mut().unwrap();
        let workshop = events
            .iter()
            .find(|event| event["title"] == "Atelier collectif")
            .unwrap()
            .clone();
        let mut repeat = workshop.clone();
        repeat["date"] = json!("2026-09-08");
        repeat.as_object_mut().unwrap().remove("uid");
        events.push(repeat);
        let answer = typed(&options, &Choices::default(), Some(&parsed), None);
        let questions = md_inspcal::request::review_questions(&answer);
        let workshops: Vec<_> = questions["groups"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|group| group["title"] == "Atelier collectif")
            .collect();
        assert_eq!(workshops.len(), 2);
        assert_ne!(workshops[0]["uid"], workshops[1]["uid"]);
        assert!(workshops[0]["repeatKey"].is_string());
        assert_eq!(workshops[0]["repeatKey"], workshops[1]["repeatKey"]);

        // The shell writes the same label for both UIDs.
        let label = workshops[0]["options"][0]["label"].as_str().unwrap();
        let mut choices = Choices::default();
        for workshop in &workshops {
            let uid = workshop["uid"].as_str().unwrap().to_owned();
            choices.groups.insert(uid, label.to_owned());
        }
        let chosen = typed(&options, &choices, Some(&parsed), None);
        let chosen = sessions(&chosen.selected, chosen.calendar.as_deref()).unwrap();
        let picked: Vec<_> = chosen
            .iter()
            .filter(|s| s.title.starts_with("Atelier collectif"))
            .collect();
        assert_eq!(picked.len(), 2, "{picked:?}");
        assert!(picked.iter().all(|s| !s.tentative));
        assert_ne!(picked[0].date, picked[1].date);
    }

    #[test]
    fn exports_keep_uids_and_cancel_what_a_correction_removed() {
        use md_inspcal::request::{Choices, Options};
        let _serial = serial();
        let options = Options::default();
        let original = typed(
            &options,
            &Choices::default(),
            None,
            Some("Edt du 07.09.2026 au 11.09.2026.pdf"),
        );
        let corrected = typed(
            &options,
            &Choices::default(),
            None,
            Some("Edt du 07.09.2026 au 11.09.2026 corrige.pdf"),
        );
        let first = String::from_utf8(
            md_inspcal::week::export_calendar(&original.selected, &[], "", None).unwrap(),
        )
        .unwrap();
        assert!(first.contains("BEGIN:VCALENDAR") && first.contains("TZID=Europe/Paris"));
        assert!(!first.contains("STATUS:CANCELLED"));
        let old: Vec<String> = md_inspcal::week::sessions(&original.selected, None)
            .unwrap()
            .into_iter()
            .map(|s| s.uid)
            .collect();
        let new: Vec<String> = md_inspcal::week::sessions(&corrected.selected, None)
            .unwrap()
            .into_iter()
            .map(|s| s.uid)
            .collect();
        let gone: Vec<&String> = old.iter().filter(|uid| !new.contains(uid)).collect();
        let second = String::from_utf8(
            md_inspcal::week::export_calendar(
                &corrected.selected,
                std::slice::from_ref(&original.selected),
                "",
                Some(1440),
            )
            .unwrap(),
        )
        .unwrap();
        for uid in &new {
            assert!(second.contains(&format!("UID:{uid}")), "{uid} kept");
        }
        if !gone.is_empty() {
            assert!(
                second.contains("STATUS:CANCELLED"),
                "removed sessions are cancelled"
            );
        }
        assert!(second.contains("BEGIN:VALARM"));
        assert!(second.contains("TRIGGER:-P1D"));
    }
}
