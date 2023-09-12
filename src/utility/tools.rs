use ::std::ffi::{c_char, CStr};

pub fn char_array_to_string(raw_string_array: &[c_char]) -> String {
    let raw_string = unsafe {
        let pointer = raw_string_array.as_ptr();
        CStr::from_ptr(pointer)
    };

    raw_string
        .to_str()
        .expect("Failed to convert vulkan raw string.")
        .to_owned()
}

pub fn str_to_char_array(s: &str) -> &[c_char] {
    unsafe { std::mem::transmute(s.as_bytes()) }
}
