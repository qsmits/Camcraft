//! The stamp hasher gives the combined digest of a plain hasher, and each
//! part gets only its own writes (#4479).
//! Provenance: our own tests of our own staleness design.

use std::hash::{DefaultHasher, Hash, Hasher};

use super::*;

/// One write of each kind, in the same order on both hashers.
fn feed(h: &mut impl Hasher) {
    h.write(b"camcraft-op-stamp-v4");
    h.write(&[]);
    h.write_u8(0xC1);
    h.write_u16(0xBEEF);
    h.write_u32(7);
    h.write_u64(u64::MAX - 3);
    h.write_u128(0x0123_4567_89AB_CDEF_0123_4567_89AB_CDEF);
    h.write_usize(42);
    h.write_i8(-1);
    h.write_i16(-300);
    h.write_i32(-70_000);
    h.write_i64(i64::MIN);
    h.write_i128(-5);
    h.write_isize(-9);
    h.write(&1.25_f64.to_bits().to_le_bytes());
    "a str through Hash".hash(h);
    [1u8, 2, 3].hash(h);
}

#[test]
fn the_hasher_gives_the_same_digest_as_a_plain_hasher_for_every_write() {
    let mut plain = DefaultHasher::new();
    feed(&mut plain);
    let mut ours = StampHasher::new();
    feed(&mut ours);
    assert_eq!(ours.finish(), plain.finish());

    // The same with the writes spread over parts: a part never changes
    // the combined stream.
    let mut spread = StampHasher::new();
    spread.set_part(StampPart::Version);
    spread.write(b"camcraft-op-stamp-v4");
    spread.scoped(StampPart::Tool, |h| h.write(&[]));
    spread.set_part(StampPart::Prior);
    spread.write_u8(0xC1);
    spread.set_part(StampPart::Stock);
    spread.write_u16(0xBEEF);
    spread.write_u32(7);
    spread.write_u64(u64::MAX - 3);
    spread.write_u128(0x0123_4567_89AB_CDEF_0123_4567_89AB_CDEF);
    spread.write_usize(42);
    spread.write_i8(-1);
    spread.write_i16(-300);
    spread.write_i32(-70_000);
    spread.write_i64(i64::MIN);
    spread.write_i128(-5);
    spread.write_isize(-9);
    spread.write(&1.25_f64.to_bits().to_le_bytes());
    "a str through Hash".hash(&mut spread);
    [1u8, 2, 3].hash(&mut spread);
    assert_eq!(spread.finish(), plain.finish());
}

#[test]
fn a_part_gets_only_its_own_writes() {
    let mut a = StampHasher::new();
    a.set_part(StampPart::Tool);
    a.write_u64(1);
    a.set_part(StampPart::Stock);
    a.write_u64(2);
    let mut b = StampHasher::new();
    b.set_part(StampPart::Tool);
    b.write_u64(1);
    b.set_part(StampPart::Stock);
    b.write_u64(3);
    let (pa, pb) = (a.parts(), b.parts());
    assert_eq!(pa.get(StampPart::Tool), pb.get(StampPart::Tool));
    assert_ne!(pa.get(StampPart::Stock), pb.get(StampPart::Stock));
    assert_eq!(pa.moved(&pb), vec![StampPart::Stock]);
    let mut one = DefaultHasher::new();
    one.write_u64(1);
    assert_eq!(pa.get(StampPart::Tool), Some(one.finish()), "a part is a plain digest of its writes");
    // `scoped` goes back to the part before.
    let mut c = StampHasher::new();
    c.set_part(StampPart::Geometry);
    let r = c.scoped(StampPart::Heights, |h| {
        h.write_u8(9);
        5
    });
    assert_eq!(r, 5);
    assert_eq!(c.set_part(StampPart::Params), StampPart::Geometry);
}

#[test]
fn rebase_opens_with_the_digest_so_far() {
    let mut plain = DefaultHasher::new();
    plain.write(b"base");
    let base = plain.finish();
    let mut area = DefaultHasher::new();
    area.write_u64(base);
    area.write(b"camcraft-area-v1");

    let mut ours = StampHasher::new();
    ours.write(b"base");
    let params_before = ours.parts().get(StampPart::Params);
    ours.rebase();
    assert_eq!(ours.parts().get(StampPart::Params), params_before, "the digest is not written to a part");
    ours.set_part(StampPart::Area);
    ours.write(b"camcraft-area-v1");
    assert_eq!(ours.finish(), area.finish());
}

#[test]
fn an_unknown_part_is_never_moved() {
    let mut known = PartStamps::default();
    let mut other = PartStamps::default();
    for p in StampPart::ALL {
        known.set(p, 1);
    }
    other.set(StampPart::Stock, 2);
    assert_eq!(known.moved(&other), vec![StampPart::Stock], "the parts that `other` does not know never move");
    assert!(!known.all_moved(&other));
    assert!(PartStamps::default().moved(&known).is_empty());
    for p in StampPart::ALL {
        other.set(p, 2);
    }
    assert!(known.all_moved(&other));
    assert_eq!(known.moved(&other), StampPart::ASK_ORDER.to_vec());
}

#[test]
fn each_key_reads_back_and_the_orders_hold_every_part() {
    for p in StampPart::ALL {
        assert_eq!(StampPart::from_key(p.key()), Some(p));
        assert!(StampPart::ASK_ORDER.contains(&p));
    }
    assert_eq!(StampPart::from_key("colour"), None);
    // D2: the stock and the setup come before the heights, the version last.
    let at = |p| StampPart::ASK_ORDER.iter().position(|&q| q == p);
    assert!(at(StampPart::Stock) < at(StampPart::Heights));
    assert!(at(StampPart::Setup) < at(StampPart::Heights));
    assert_eq!(at(StampPart::Version), Some(8));
}
