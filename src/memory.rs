/// one anonymous mmap that the guest sees as physical memory starting at address 0.
pub(crate) struct GuestMemory {
    ptr: *mut u8,
    len: usize,
}

impl GuestMemory {
    /// mmap `len` bytes, read+write, MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE.
    pub(crate) fn new(len: usize) -> crate::Result<GuestMemory> { todo!() }
    pub(crate) fn len(&self) -> usize { todo!() }
    /// Host address of the block, for kvm_userspace_memory_region.userspace_addr.
    pub(crate) fn host_addr(&self) -> u64 { todo!() }
    /// The whole block as a slice. Safe because the guest only runs inside Vm::run(&mut self),
    /// so it cannot write while anyone holds this borrow.
    pub(crate) fn as_slice(&self) -> &[u8] { todo!() }
    pub(crate) fn as_mut_slice(&mut self) -> &mut [u8] { todo!() }
}

impl Drop for GuestMemory {
    /// munmap.
    fn drop(&mut self) { todo!() }
}