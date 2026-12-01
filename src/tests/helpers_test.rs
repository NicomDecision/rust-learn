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

  #[test]
  #[should_panic]
  fn test_gen_numbers_0_returns_empty() {
    helpers::gen_numbers(0);
  }

  #[test]
  fn test_gen_numbers_values_are_unique_and_in_range() {
    for _ in 0..100 {
      let result = helpers::gen_numbers(10);
      let mut sorted = result.clone();
      sorted.sort();
      sorted.dedup();
      assert_eq!(sorted.len(), result.len());
      assert!(result.iter().all(|&n| n <= 10));
    }
  }

  #[test]
  #[should_panic]
  fn test_gen_numbers_above_10_panics() {
    helpers::gen_numbers(11);
  }
}
