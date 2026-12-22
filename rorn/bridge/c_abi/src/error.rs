#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RornStatus {
    Ok = 0,
    ErrNull = 1,
    ErrLex = 2,
    ErrParse = 3,
    ErrIo = 4,
    ErrInternal = 5,
}
