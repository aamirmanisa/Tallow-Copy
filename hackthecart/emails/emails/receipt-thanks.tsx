import {
  Body,
  Container,
  Head,
  Heading,
  Hr,
  Html,
  Preview,
  Section,
  Text,
} from "@react-email/components";
import * as React from "react";
import { container, footer, heading, main, paragraph } from "./_theme";

interface Props {
  firstName?: string;
  itemsExtracted?: number;
  reputation?: number;
  badge?: string;
}

export default function ReceiptThanksEmail({
  firstName = "there",
  itemsExtracted = 0,
  reputation = 0,
  badge = "Contributor",
}: Props) {
  return (
    <Html>
      <Head />
      <Preview>Thanks for contributing to ground truth.</Preview>
      <Body style={main}>
        <Container style={container}>
          <Heading style={heading}>Thanks, {firstName}.</Heading>
          <Text style={paragraph}>
            Your receipt added <b>{itemsExtracted}</b> verified prices to the
            HackTheCart ground-truth dataset. Every receipt makes the next price more
            honest — for everyone.
          </Text>
          <Hr style={{ borderColor: "#1f2a44" }} />
          <Section>
            <Text style={paragraph}>
              <b>Your status</b>
              <br />
              Badge: <span style={{ color: "#38bdf8" }}>{badge}</span>
              <br />
              Reputation: {reputation}
            </Text>
          </Section>
          <Text style={footer}>
            Privacy: we strip names, card numbers, and locations before storing
            anything. You stay anonymous.
          </Text>
        </Container>
      </Body>
    </Html>
  );
}
