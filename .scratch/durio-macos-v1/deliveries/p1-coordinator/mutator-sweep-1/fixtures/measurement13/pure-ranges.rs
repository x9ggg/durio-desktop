// 仅附加到隔离测量副本的 run_manager.rs；不会构造 Fx 或启动进程。
#[cfg(test)]
mod sweep_memory_ranges {
    #[test]
    fn one_sequence_is_a_number_and_a_range_keeps_both_ends() {
        assert_eq!(super::seq_range(7, 7), "7");
        assert_eq!(super::seq_range(7, 11), "7–11");
    }
}
