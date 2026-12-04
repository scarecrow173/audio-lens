#![feature(stmt_expr_attributes)]
#![feature(proc_macro_hygiene)]

#[kani::proof]
fn push_len_raw() {
    let n: usize = kani::any();
    kani::assume(n <= 4);
    let mut v: Vec<u8> = Vec::with_capacity(n);
    let mut i = 0usize;
    #[kani::loop_invariant(i <= n && unsafe { *(&v as *const Vec<u8> as *const usize).add(2) } == i)]
    #[kani::loop_modifies(&i, std::ptr::slice_from_raw_parts(v.as_ptr(), n), unsafe { (&v as *const Vec<u8> as *const usize).add(2) })]
    while i < n {
        v.push(7);
        i += 1;
    }
    assert_eq!(v.len(), n);
}
