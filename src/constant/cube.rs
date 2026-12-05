use super::{Budget, Fault, Q, factor, gcd};

/// The positive real cube root of top/bottom. Both are square-free and coprime.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct CubeClass {
    pub top: u64,
    pub bottom: u64,
}

impl CubeClass {
    pub const ONE: Self = Self { top: 1, bottom: 1 };

    pub fn is_one(self) -> bool {
        self == Self::ONE
    }

    pub fn decompose(n: u32, budget: &mut Budget) -> Result<(u64, Self), Fault> {
        let mut outside = 1;
        let mut class = Self::ONE;
        factor(n, budget, |p, e| {
            outside *= p.pow(e / 3);
            match e % 3 {
                1 => class.top *= p,
                2 => {
                    outside *= p;
                    class.bottom *= p;
                }
                _ => {}
            }
        })?;
        Ok((outside, class))
    }

    pub fn product(self, other: Self, coefficient: &mut Q) -> Result<Self, Fault> {
        if self.is_one() {
            return Ok(other);
        }
        if other.is_one() {
            return Ok(self);
        }
        let cancel = gcd(self.top, other.bottom);
        let reverse = gcd(other.top, self.bottom);
        let (a, b) = (self.top / cancel, other.top / reverse);
        let (c, d) = (self.bottom / reverse, other.bottom / cancel);
        let (p, q) = (gcd(a, b), gcd(c, d));
        // A repeated factor p contributes p outside and 1/p inside the root.
        let key = |x: u64, y: u64, z: u64| {
            x.checked_mul(y)
                .and_then(|v| v.checked_mul(z))
                .ok_or_else(|| Fault::limit("cube-root basis key exceeds 64 bits"))
        };
        let top = key(a / p, b / p, q)?;
        let bottom = key(c / q, d / q, p)?;
        *coefficient *= Q::new(p.into(), q.into());
        Ok(Self { top, bottom })
    }
}
