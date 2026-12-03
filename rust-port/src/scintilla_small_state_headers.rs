//! Small inline state predicates and range arithmetic from supporting headers.
#[unsafe(no_mangle)]
extern "C" fn notex_special_representation_may_contain(count:u16)->bool{count!=0}
#[unsafe(no_mangle)]
extern "C" fn notex_text_segment_end(start:i32,length:i32)->i32{start.wrapping_add(length)}
#[unsafe(no_mangle)]
extern "C" fn notex_edition_count_equal(edition:i32,count:i32,other_edition:i32,other_count:i32)->bool{edition==other_edition&&count==other_count}
