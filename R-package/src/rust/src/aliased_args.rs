// To test that the same object cannot be passed to multiple arguments when one
// of them is mutated or consumed.
// cf. https://github.com/yutannihilation/savvy/issues/498

use savvy::savvy;

use crate::enum_support::FooEnum;

#[savvy]
struct IntBag {
    values: Vec<i32>,
}

#[savvy]
impl IntBag {
    fn new(n: i32) -> Self {
        Self {
            values: (0..n).collect(),
        }
    }

    fn len(&self) -> savvy::Result<savvy::Sexp> {
        (self.values.len() as i32).try_into()
    }

    fn merge(&mut self, other: &IntBag) -> savvy::Result<()> {
        for v in &other.values {
            self.values.push(*v);
        }
        Ok(())
    }

    fn merge_optional(&mut self, other: Option<&IntBag>) -> savvy::Result<()> {
        match other {
            Some(other) => self.merge(other),
            None => Ok(()),
        }
    }

    fn same_len(&self, other: &IntBag) -> savvy::Result<savvy::Sexp> {
        (self.values.len() == other.values.len()).try_into()
    }

    fn same_len_consume(&self, other: IntBag) -> savvy::Result<savvy::Sexp> {
        self.same_len(&other)
    }
}

#[savvy]
fn merge_int_bag(x: &IntBag, y: &mut IntBag) -> savvy::Result<()> {
    y.merge(x)
}

// Enums are not external pointers, so the same one can be passed twice.
#[savvy]
fn is_same_foo_enum(x: FooEnum, y: FooEnum) -> savvy::Result<savvy::Sexp> {
    (x as i32 == y as i32).try_into()
}
