#[cfg(test)]
mod helpers_tests {
    use crate::helpers;

    #[test]
    fn test_gen_numgers_1() {
        let result = helpers::gen_numbers(1);
        assert!(result.len() == 1);
    }

    #[test]
    fn test_gen_numgers_10() {
        let result = helpers::gen_numbers(10);
        assert!(result.len() == 10);
    }
}
