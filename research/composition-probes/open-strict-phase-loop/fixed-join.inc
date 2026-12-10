    /// Same ordinary birth, with the fixed operand decoded once per phase.
    #[inline(always)]
    fn join_fixed<const SIDE: usize>(
        &mut self,
        fixed: u32,
        fixed_id: u32,
        fixed_len: u32,
        payload: &mut Option<u128>,
        variable: u32,
    ) -> u32 {
        // AUDIT_FIXED_ENTRY
        let result = if fixed == 0 {
            variable
        } else if variable == 0 {
            fixed
        } else {
            let variable_id = variable & ID_MASK;
            let tag = variable >> ID_BITS;
            let variable_len = if tag < SATURATED { tag } else { self.len(variable_id) };
            let len = fixed_len + variable_len;
            let id = ((self.top - self.base) / RULE) as u32 + 257;
            let rule = if len < INLINE as u32 {
                let fixed_payload = match *payload {
                    Some(value) => value,
                    None => {
                        let value = self.short_payload(fixed_id);
                        *payload = Some(value);
                        value
                    }
                };
                let variable_payload = self.short_payload(variable_id);
                let bytes = if SIDE == 1 {
                    fixed_payload | (variable_payload << (8 * fixed_len))
                } else {
                    variable_payload | (fixed_payload << (8 * variable_len))
                } | (u128::from(len) << 120);
                [bytes as u32, (bytes >> 32) as u32, (bytes >> 64) as u32, (bytes >> 96) as u32]
            } else if SIDE == 1 {
                [fixed_id, variable_id, len, u32::MAX]
            } else {
                [variable_id, fixed_id, len, u32::MAX]
            };
            self.a[self.top..self.top + RULE].copy_from_slice(&rule);
            self.top += RULE;
            (len.min(SATURATED) << ID_BITS) | id
        };
        // AUDIT_FIXED_EXIT
        result
    }

