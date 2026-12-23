// Provenance: our own pins of the post of one program (flow slice 47a) over our
// own two-mount fixture.
use camcraft_app::commands::EditOperationParams;
use camcraft_app::posting::job::{check_here, planned};

use super::*;

fn one(dir: &Path, setup: &str) -> PostRequest {
    PostRequest::One { path: dir.join("job.nc"), setups: vec![setup.to_owned()] }
}

fn bytes(dir: &Path, name: &str) -> Vec<u8> {
    std::fs::read(dir.join(name)).expect("a file")
}

/// The file is the one that a whole post writes, byte for byte and with the same
/// name, from the job and from the window; the other file is not touched.
#[test]
fn one_program_is_the_file_of_the_whole_post() {
    let live = two_mounts();
    assert_eq!(planned(&live), [vec!["Setup1".to_owned()], vec!["Setup2".to_owned()]]);
    let whole = Folder::new("one-whole");
    let Outcome::Posted(_) = job(&live, &program(&whole.0)) else { panic!("the fixture posts") };
    let both = names(&whole.0);
    assert_eq!(both.len(), 2, "{both:?}");
    for (k, setup) in ["Setup1", "Setup2"].into_iter().enumerate() {
        let alone = Folder::new(&format!("one-{setup}"));
        std::fs::write(alone.0.join(&both[1 - k]), "an older program").expect("written");
        let Outcome::Posted(files) = job(&live, &one(&alone.0, setup)) else { panic!("{setup} posts") };
        assert_eq!(files.len(), 1);
        assert_eq!(bytes(&alone.0, &both[k]), bytes(&whole.0, &both[k]), "{setup}");
        assert_eq!(bytes(&alone.0, &both[1 - k]), b"an older program", "the other file stays");
        std::fs::remove_file(alone.0.join(&both[k])).expect("removed");
        assert!(matches!(publish(check_here(&live, one(&alone.0, setup)).expect("passes")), Ok(Published::Mounts(f)) if f.len() == 1));
        assert_eq!(bytes(&alone.0, &both[k]), bytes(&whole.0, &both[k]), "{setup}, in the window");
    }
}

/// The whole document is judged: what holds Setup1 holds the program of Setup2
/// too, with the same words, and nothing is written.
#[test]
fn a_refusal_in_another_program_holds_this_one() {
    let live = two_mounts();
    let mut h = History::default();
    let mut deeper = face();
    if let OpParams::Face { cut_z, .. } = &mut deeper {
        *cut_z = Height::fixed(19.0);
    }
    h.execute(&live, EditOperationParams::new(&live, "Face1", deeper).expect("an edit"));
    let dir = Folder::new("one-held");
    let Outcome::Refused(whole) = job(&live, &program(&dir.0)) else { panic!("Face1 is not generated again") };
    for setup in ["Setup1", "Setup2"] {
        let Outcome::Refused(why) = job(&live, &one(&dir.0, setup)) else { panic!("{setup} went out") };
        assert_eq!(why, whole);
        assert_eq!(check_here(&live, one(&dir.0, setup)).err().map(|why| why.to_string()), Some(whole.clone()));
    }
    assert!(names(&dir.0).is_empty(), "nothing is written");
}

/// A setup without a file of its own is refused by name, never the whole program.
#[test]
fn a_setup_without_its_own_program_is_refused() {
    let dir = Folder::new("one-none");
    let Outcome::Refused(why) = job(&two_mounts(), &one(&dir.0, "Setup3")) else { panic!("there is no Setup3") };
    assert!(why.contains("no program of Setup3"), "{why}");
    let Outcome::Refused(why) = job(&two_setups().0, &one(&dir.0, "Setup1")) else { panic!("one program") };
    assert!(!why.is_empty());
    assert!(names(&dir.0).is_empty());
}
