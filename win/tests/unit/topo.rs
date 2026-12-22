//! Record-level assertions of the topology parsers.
//!
//! The parsers walk raw kernel records through private helpers, so the tests
//! feed them synthetic `SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX` buffers.

use std::{
  io,
  mem::{offset_of, size_of, size_of_val},
};

use super::*;

/// Serializes one group affinity into its native record bytes.
fn ga_byte(affinity: &GROUP_AFFINITY) -> [u8; size_of::<GROUP_AFFINITY>()] {
  let mut out = [0u8; size_of::<GROUP_AFFINITY>()];
  out[..size_of::<usize>()].copy_from_slice(&affinity.Mask.to_ne_bytes());
  let group_off = size_of::<usize>();
  out[group_off..group_off + size_of::<u16>()].copy_from_slice(&affinity.Group.to_ne_bytes());
  out
}

/// Writes `ga_li` starting at `head` inside `body`.
fn put_ga_li(body: &mut [u8], head: usize, ga_li: &[GROUP_AFFINITY]) {
  body[head..]
    .as_chunks_mut::<{ size_of::<GROUP_AFFINITY>() }>()
    .0
    .iter_mut()
    .zip(ga_li)
    .for_each(|(dst, affinity)| dst.copy_from_slice(&ga_byte(affinity)));
}

/// Builds a group affinity for the synthetic records.
fn ga(group: u16, mask: usize) -> GROUP_AFFINITY {
  GROUP_AFFINITY {
    Mask: mask,
    Group: group,
    Reserved: [0; 3],
  }
}

/// Builds an 8-byte record header with an explicit record size.
fn head(rel: LOGICAL_PROCESSOR_RELATIONSHIP, size: u32) -> Vec<u8> {
  let mut out = vec![0u8; REC_BODY_OFF];
  out[..size_of::<u32>()].copy_from_slice(&rel.to_ne_bytes());
  out[size_of::<u32>()..].copy_from_slice(&size.to_ne_bytes());
  out
}

/// Builds one record whose size matches `body`.
fn rec(rel: LOGICAL_PROCESSOR_RELATIONSHIP, body: &[u8]) -> Vec<u8> {
  let size = REC_BODY_OFF + body.len();
  let mut out = vec![0u8; size];
  out[..size_of::<u32>()].copy_from_slice(&rel.to_ne_bytes());
  out[size_of::<u32>()..REC_BODY_OFF].copy_from_slice(&u32::try_from(size).unwrap().to_ne_bytes());
  out[REC_BODY_OFF..].copy_from_slice(body);
  out
}

/// Builds one `NUMA_NODE_RELATIONSHIP` body with an explicit group count.
fn numa_body(node: u32, group_cnt: u16, ga_li: &[GROUP_AFFINITY]) -> Vec<u8> {
  let head_off = offset_of!(NUMA_NODE_RELATIONSHIP, Anonymous);
  let mut body = vec![0u8; head_off + size_of_val(ga_li)];
  body[offset_of!(NUMA_NODE_RELATIONSHIP, NodeNumber)..][..size_of::<u32>()]
    .copy_from_slice(&node.to_ne_bytes());
  body[offset_of!(NUMA_NODE_RELATIONSHIP, GroupCount)..][..size_of::<u16>()]
    .copy_from_slice(&group_cnt.to_ne_bytes());
  put_ga_li(&mut body, head_off, ga_li);
  body
}

/// Builds one `PROCESSOR_RELATIONSHIP` body.
fn core_body(eff: u8, ga_li: &[GROUP_AFFINITY]) -> Vec<u8> {
  let head_off = offset_of!(PROCESSOR_RELATIONSHIP, GroupMask);
  let mut body = vec![0u8; head_off + size_of_val(ga_li)];
  body[offset_of!(PROCESSOR_RELATIONSHIP, EfficiencyClass)] = eff;
  body[offset_of!(PROCESSOR_RELATIONSHIP, GroupCount)..][..size_of::<u16>()]
    .copy_from_slice(&(ga_li.len() as u16).to_ne_bytes());
  put_ga_li(&mut body, head_off, ga_li);
  body
}

/// Builds one processor-core record.
fn core_rec(eff: u8, ga_li: &[GROUP_AFFINITY]) -> Vec<u8> {
  rec(RelationProcessorCore, &core_body(eff, ga_li))
}

// A 64-bit group mask holds 64 bits; on 32-bit `KAFFINITY` only 32.
#[cfg(target_pointer_width = "64")]
#[test]
fn parse_multi_group() {
  let numa_li = [(0u16, u64::MAX, NumaId(0)), (1, u64::MAX, NumaId(1))];
  let filter = ProcFilter {
    group_li: vec![0, 1],
    mask: None,
  };
  // 32 SMT pairs in group 0 and 4 in group 1: ids span 72 logical CPUs.
  let buf: Vec<u8> = [(0u16, 32u32), (1, 4)]
    .into_iter()
    .flat_map(|(group, cnt)| (0..cnt).map(move |core| ga(group, 0b11usize << (core * 2))))
    .flat_map(|affinity| core_rec(0, &[affinity]))
    .collect();
  let cpu_li = parse_cpu_buf(&buf, &numa_li, &filter).unwrap();

  assert_eq!(cpu_li.len(), 72);
  let id_li: Vec<u16> = cpu_li.iter().map(|cpu| cpu.id).collect();
  assert_eq!(id_li, (0..72u16).collect::<Vec<_>>());
  // SMT siblings share one physical core and one NUMA node.
  assert!(cpu_li.as_chunks::<2>().0.iter().all(|pair| {
    pair[0].numa == pair[1].numa
      && pair[0].smt_group == pair[1].smt_group
      && pair[0].id + 1 == pair[1].id
  }));
  // The output is sorted by node, physical core and CPU id.
  assert!(cpu_li.windows(2).all(|win| {
    (win[0].numa, win[0].smt_group, win[0].id) <= (win[1].numa, win[1].smt_group, win[1].id)
  }));
  assert!(cpu_li[..64].iter().all(|cpu| cpu.numa == NumaId(0)));
  assert!(cpu_li[64..].iter().all(|cpu| cpu.numa == NumaId(1)));
}

#[test]
fn parse_efficiency_class() {
  let numa_li = [(0u16, u64::MAX, NumaId(0))];
  let filter = ProcFilter {
    group_li: vec![0],
    mask: None,
  };
  let buf: Vec<u8> = [(1u8, 0b01usize), (0, 0b10)]
    .into_iter()
    .flat_map(|(eff, mask)| core_rec(eff, &[ga(0, mask)]))
    .collect();
  let cpu_li = parse_cpu_buf(&buf, &numa_li, &filter).unwrap();
  let kind_of = |id: u16| cpu_li.iter().find(|cpu| cpu.id == id).map(|cpu| cpu.kind);
  assert_eq!(kind_of(0), Some(CoreKind::Perf));
  assert_eq!(kind_of(1), Some(CoreKind::Eff));

  // A homogeneous machine reports one class, so every core is a performance
  // core.
  let buf: Vec<u8> = (0..2usize)
    .flat_map(|bit| core_rec(0, &[ga(0, 1 << bit)]))
    .collect();
  let cpu_li = parse_cpu_buf(&buf, &numa_li, &filter).unwrap();
  assert!(cpu_li.iter().all(|cpu| cpu.kind == CoreKind::Perf));
}

#[test]
fn parse_numa_form() {
  // `RelationNumaNode` reports `GroupCount == 0` with one group mask, while
  // `RelationNumaNodeEx` reports each group explicitly.
  let buf = [
    rec(RelationNumaNode, &numa_body(0, 0, &[ga(0, 0xF)])),
    rec(
      RelationNumaNodeEx,
      &numa_body(1, 2, &[ga(0, 0xF), ga(1, 0xF)]),
    ),
  ]
  .concat();
  let numa_li = parse_numa_buf(&buf).unwrap();
  assert_eq!(
    numa_li,
    [
      (0, 0xF, NumaId(0)),
      (0, 0xF, NumaId(1)),
      (1, 0xF, NumaId(1))
    ]
  );
}

#[test]
fn numa_of_rejects_missing_mapping() {
  assert!(
    numa_of(0, 0, &[]).is_err(),
    "an unmapped CPU affinity cannot default to a node"
  );
  assert_eq!(numa_of(0, 3, &[(0, 0b1000, NumaId(2))]).unwrap(), NumaId(2));
}

#[test]
fn parse_rejects_zero_group_count() {
  // The `Ex` form states the group count, so zero means the record is broken.
  let buf = rec(RelationNumaNodeEx, &numa_body(0, 0, &[]));
  assert!(parse_numa_buf(&buf).is_err());

  let filter = ProcFilter {
    group_li: vec![0],
    mask: None,
  };
  assert!(parse_cpu_buf(&core_rec(0, &[]), &[], &filter).is_err());
}

#[test]
fn parse_filter_placement() {
  let numa_li = [(0u16, u64::MAX, NumaId(0))];
  // Bits 0 and 2 survive the process mask, bit 1 does not.
  let filter = ProcFilter {
    group_li: vec![0],
    mask: Some(0b101),
  };
  let id_li: Vec<u16> = parse_cpu_buf(&core_rec(0, &[ga(0, 0b111)]), &numa_li, &filter)
    .unwrap()
    .iter()
    .map(|cpu| cpu.id)
    .collect();
  assert_eq!(id_li, [0, 2]);

  // A group outside the process set is dropped even when its bit is set.
  let filter = ProcFilter {
    group_li: vec![0],
    mask: None,
  };
  assert!(
    parse_cpu_buf(&core_rec(0, &[ga(1, 0b1)]), &numa_li, &filter)
      .unwrap()
      .is_empty()
  );

  // A group past `GROUP_NUM_MAX` cannot be encoded into a CPU id.
  let filter = ProcFilter {
    group_li: vec![GROUP_NUM_MAX],
    mask: None,
  };
  assert!(
    parse_cpu_buf(&core_rec(0, &[ga(GROUP_NUM_MAX, 0b1)]), &numa_li, &filter)
      .unwrap()
      .is_empty()
  );
}

#[test]
fn parse_malformed_header() {
  let bad_li: [Vec<u8>; 3] = [
    // Record size below the relationship header.
    head(RelationNumaNode, 4),
    // Record running past the end of the buffer.
    head(RelationNumaNode, u32::MAX),
    // Too few bytes for the record header itself.
    head(RelationNumaNode, REC_BODY_OFF as u32)[..4].to_vec(),
  ];
  for bad in bad_li {
    let err = parse_numa_buf(&bad).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
  }
  assert!(parse_numa_buf(&[]).unwrap().is_empty());
}
