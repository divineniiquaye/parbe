CREATE TABLE app.expenses (
  id                    uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id                uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  property_id           uuid NOT NULL REFERENCES app.properties(id),
  category              text NOT NULL CHECK (category IN (
    -- bills (billing period required)
    'electricity','water','gas','internet','tv_subscription','waste_collection','service_charge',
    'security_service','generator_fuel','property_rates',
    -- repairs and upkeep
    'bulb_replacement','ac_service','plumbing','electrical_repair','painting','pest_control',
    'appliance_repair','carpentry','locksmith','roofing','generator_service','water_tank_cleaning',
    'landscaping','deep_cleaning',
    -- supplies and other
    'cleaning_supplies','toiletries','linens','furniture','payment_fees','other')),
  spent_on              date NOT NULL,
  amount_minor          bigint NOT NULL CHECK (amount_minor > 0),
  currency              char(3) NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
  payee_name            text NOT NULL CHECK (char_length(payee_name) BETWEEN 1 AND 120),
  payee_kind            text NOT NULL CHECK (payee_kind IN ('vendor','person')),
  description           text NOT NULL DEFAULT '' CHECK (char_length(description) <= 2000),
  reference             text NOT NULL DEFAULT '' CHECK (char_length(reference) <= 80),
  period_start          date,
  period_end            date,
  maintenance_ticket_id uuid REFERENCES app.maintenance_tickets(id) ON DELETE SET NULL,
  created_by            uuid NOT NULL REFERENCES app.users(id),
  created_at            timestamptz NOT NULL DEFAULT now(),
  updated_at            timestamptz NOT NULL DEFAULT now(),
  CHECK ((period_start IS NULL) = (period_end IS NULL)),
  CHECK (period_end IS NULL OR (period_end >= period_start AND period_end - period_start <= 366))
);
CREATE INDEX expenses_org_spent_idx    ON app.expenses (org_id, spent_on DESC, id);
CREATE INDEX expenses_org_property_idx ON app.expenses (org_id, property_id, spent_on);
CREATE INDEX expenses_org_category_idx ON app.expenses (org_id, category);
CREATE TRIGGER expenses_updated_at BEFORE UPDATE ON app.expenses FOR EACH ROW EXECUTE FUNCTION app.set_updated_at();
