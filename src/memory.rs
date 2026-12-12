/// one anonymous mmap that the guest sees as physical memory starting at address 0.
pub(crate) struct GuestMemory {
    ptr: *mut u8,
    len: usize,
}

impl GuestMemory {
    /// returns BadMemorySize when len is 0 or not a multiple of 4096
    pub(crate) fn new(len: usize) -> crate::Result<GuestMemory> {
        if len == 0 || !len.is_multiple_of(4096) {
            return Err(crate::Error::BadMemorySize(len));
        }
        let flags = libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_NORESERVE;
        let prot = libc::PROT_READ | libc::PROT_WRITE;

        // SAFETY: this mapping does not touch any existing memory, the arguments have been validated already, and the retval from the call is immediately checked before usage
        let ret = unsafe { libc::mmap(std::ptr::null_mut(), len, prot, flags, -1, 0) };
        if ret == libc::MAP_FAILED {
            return Err(crate::Error::Mmap(std::io::Error::last_os_error()));
        }

        Ok(GuestMemory {
            ptr: ret.cast(),
            len,
        })
    }

    pub(crate) fn len(&self) -> usize {
        self.len
    }
    /// Host address of the block, for kvm_userspace_memory_region.userspace_addr.
    pub(crate) fn host_addr(&self) -> u64 {
        self.ptr as usize as u64
    }

    /// The whole block as a slice. Safe because the guest only runs inside Vm::run(&mut self),
    /// so it cannot write while anyone holds this borrow.

    // SAFETY FOR BOTH FUNCTIONS: host_addr was constructed only by a checked mmap call, which proves that the ptr is nonnull && page-aligned
    // .. new() checked len's validity already.
    // .. MAP_ANONYMOUS -> mapping is already zeroed -> valid bytes.
    pub(crate) fn as_slice(&self) -> &[u8] {
        // SAFETY: guest writes occur only with run(&mut self), so this doesn't overlap w/ the shared borrow
        unsafe { std::slice::from_raw_parts(self.ptr, self.len()) }
    }
    /// acts as a write lock
    pub(crate) fn as_mut_slice(&mut self) -> &mut [u8] {
        // SAFETY: &mut self guarantees no other slice exists. this creates a lock-like ordering.
        unsafe { std::slice::from_raw_parts_mut(self.ptr, self.len()) }
    }
}

impl Drop for GuestMemory {
    fn drop(&mut self) {
        // SAFETY: ptr, len were already returned by mmap. drop only runs once. &mut self -> no other slices are alive. Vm field order -> KVM's already released the memory
        let ret = unsafe { libc::munmap(self.ptr.cast(), self.len()) };
        debug_assert_eq!(ret, 0); // this literally cannot fail if the code is correct.. mmap() already accepted the host_addr, len, implying our code is wrong if this errs
    }
}
