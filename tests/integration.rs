use rustlead::gen::generate_csv;
use rustlead::pipeline::{run_pipeline, Options};
use std::io::Write;

fn temp(name: &str) -> String {
    let dir = std::env::temp_dir().join(format!("rustlead-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name).to_string_lossy().to_string()
}

#[test]
fn end_to_end_csv() {
    let input = temp("in.csv");
    let out = temp("out.csv");
    let jsonl = temp("out.jsonl");
    let mut f = std::fs::File::create(&input).unwrap();
    writeln!(f, "First Name,Last Name,Work Email,Company,Job Title,Phone,Country").unwrap();
    writeln!(f, "ALI,KHAN,Ali.Khan+news@ACME.com,Acme Technologies Pvt Ltd,CEO,0332-3171831,Pakistan").unwrap();
    writeln!(f, "Ali,Khan,ali.khan@acme.com,ACME TECHNOLOGIES,CEO,,Pakistan").unwrap(); // dup
    writeln!(f, "Sara,Malik,sara@globex.com,Globex Inc.,Marketing Manager,+44 20 7946 0958,UK").unwrap();
    writeln!(f, "Info,Desk,info@acme.com,Acme,Support,,Pakistan").unwrap(); // role
    writeln!(f, "Bad,Row,not-an-email,Nowhere,CEO,,Pakistan").unwrap(); // invalid
    writeln!(f, "Temp,User,temp@mailinator.com,,CEO,,Pakistan").unwrap(); // disposable
    drop(f);

    let stats = run_pipeline(&input, Some(&out), Some(&jsonl), &Options::default()).unwrap();
    assert_eq!(stats.input_rows, 6);
    assert_eq!(stats.kept, 2);
    assert_eq!(stats.duplicates, 1);
    assert_eq!(stats.dropped_role, 1);
    assert_eq!(stats.dropped_invalid_email, 1);
    assert_eq!(stats.dropped_disposable, 1);

    let csv = std::fs::read_to_string(&out).unwrap();
    assert!(csv.contains("Ali Khan,ali.khan+news@acme.com,Acme Technologies,CEO,+923323171831"));
    assert!(csv.contains("Sara Malik,sara@globex.com,Globex,Marketing Manager,+442079460958"));
    let jsonl_text = std::fs::read_to_string(&jsonl).unwrap();
    assert_eq!(jsonl_text.lines().count(), 2);
    assert!(jsonl_text.contains("\"confidence_score\""));
}

#[test]
fn end_to_end_jsonl_input() {
    let input = temp("in.jsonl");
    let out = temp("out2.csv");
    std::fs::write(
        &input,
        "{\"name\":\"FATIMA IQBAL\",\"email\":\"fatima@nexora.com\",\"company\":\"Nexora Labs LLC\",\"title\":\"founder\"}\n\
         {\"name\":\"Fatima Iqbal\",\"email\":\"fatima+work@nexora.com\",\"company\":\"Nexora Labs\",\"title\":\"Founder\"}\n",
    )
    .unwrap();
    let stats = run_pipeline(&input, Some(&out), None, &Options::default()).unwrap();
    assert_eq!(stats.input_rows, 2);
    assert_eq!(stats.kept, 1);
    assert_eq!(stats.duplicates, 1);
}

#[test]
fn synthetic_demo_pipeline() {
    let messy = temp("messy.csv");
    let out = temp("clean.csv");
    generate_csv(&messy, 5000, 42).unwrap();
    let stats = run_pipeline(&messy, Some(&out), None, &Options::default()).unwrap();
    assert_eq!(stats.input_rows, 5000);
    // messy generator: ~11% dropped, duplicates removed, rest kept
    assert!(stats.kept > 3000 && stats.kept < 5000, "kept={}", stats.kept);
    assert!(stats.duplicates > 0);
    assert!(stats.dropped_invalid_email > 0);
    assert!(stats.dropped_role > 0);
    assert!(stats.avg_confidence > 50.0);
}
