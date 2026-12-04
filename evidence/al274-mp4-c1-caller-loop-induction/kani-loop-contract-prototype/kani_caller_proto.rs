#![feature(stmt_expr_attributes)]
#![feature(proc_macro_hygiene)]

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct E;

fn append_chunk_samples(
    samples: &mut Vec<(u64, u32, u32)>,
    sizes: &[u32],
    idx: &mut usize,
    chunk_offset: u64,
    spc: u32,
    sd: u32,
) -> Result<(), E> {
    let mut offset = chunk_offset;
    for _ in 0..spc {
        let Some(&size) = sizes.get(*idx) else {
            return Err(E);
        };
        samples.push((offset, size, sd));
        offset = offset.checked_add(u64::from(size)).ok_or(E)?;
        *idx += 1;
    }
    Ok(())
}

fn build(sizes: &[u32], chunk_offsets: &[u64], sd: u32) -> Result<Vec<(u64,u32,u32)>, E> {
    let mut samples = Vec::with_capacity(sizes.len());
    let mut idx = 0usize;
    let mut chunk_i = 0usize;
    let witness_pos: usize = kani::any();
    #[cfg_attr(kani, kani::loop_invariant(
        chunk_i <= chunk_offsets.len()
        && idx == chunk_i
        && idx == samples.len()
        && idx <= sizes.len()
        && (!(witness_pos < idx)
            || samples[witness_pos] == (chunk_offsets[witness_pos], sizes[witness_pos], sd))
    ))]
    #[cfg_attr(kani, kani::loop_modifies(
        &samples,
        &idx,
        &chunk_i,
        std::ptr::slice_from_raw_parts(samples.as_ptr(), sizes.len())
    ))]
    #[cfg_attr(kani, kani::loop_decreases(chunk_offsets.len() - chunk_i))]
    while chunk_i < chunk_offsets.len() {
        append_chunk_samples(
            &mut samples,
            sizes,
            &mut idx,
            chunk_offsets[chunk_i],
            1,
            sd,
        )?;
        chunk_i += 1;
    }
    if idx != sizes.len() {
        return Err(E);
    }
    Ok(samples)
}

#[kani::proof]
#[kani::unwind(4)]
fn proto() {
    let sizes = kani::arbitrary::any_vec_unbounded::<u32>();
    let chunk_offsets = kani::arbitrary::any_vec_unbounded::<u64>();
    kani::assume(sizes.len() <= 8);
    kani::assume(chunk_offsets.len() <= 8);
    kani::assume(sizes.len() == chunk_offsets.len());
    let sd: u32 = kani::any();
    let actual = build(&sizes, &chunk_offsets, sd);
    if sizes.len() == chunk_offsets.len() {
        if let Ok(map) = actual {
            assert_eq!(map.len(), sizes.len());
            let witness: usize = kani::any();
            if witness < map.len() {
                assert_eq!(map[witness], (chunk_offsets[witness], sizes[witness], sd));
            }
        }
    }
}
