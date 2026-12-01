use rand::seq::index;

pub struct Mode {
  pub name: &'static str,
  pub limit: u8,
}

pub const MODES: [Mode; 3] = [
  Mode {
    name: "Easy",
    limit: 1,
  },
  Mode {
    name: "Medium",
    limit: 5,
  },
  Mode {
    name: "Hard",
    limit: 10,
  },
];

pub fn gen_numbers(limit: u8) -> Vec<u8> {
  assert!(limit > 0 && limit <= 10);

  let mut rng = rand::rng();
  index::sample(&mut rng, 11, limit as usize)
    .into_iter()
    .map(|m| m as u8)
    .collect()
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn test_gen_numbers_1() {
    let result = gen_numbers(1);
    assert_eq!(result.len(), 1);
  }

  #[test]
  fn test_gen_numbers_10() {
    let result = gen_numbers(10);
    assert_eq!(result.len(), 10);
  }

  #[test]
  #[should_panic]
  fn test_gen_numbers_0_panics() {
    gen_numbers(0);
  }

  #[test]
  fn test_gen_numbers_values_are_unique_and_in_range() {
    for _ in 0..100 {
      let result = gen_numbers(10);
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
    gen_numbers(11);
  }
}
