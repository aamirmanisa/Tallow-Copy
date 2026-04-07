import {
  Body,
  Button,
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
import { button, container, footer, heading, main, paragraph } from "./_theme";

interface Props {
  magicLink: string;
  ip?: string;
  userAgent?: string;
  expiresInMinutes?: number;
}

export default function PasswordResetEmail({
  magicLink,
  ip = "unknown",
  userAgent = "unknown device",
  expiresInMinutes = 15,
}: Props) {
  return (
    <Html>
      <Head />
      <Preview>Your HackTheCart sign-in link</Preview>
      <Body style={main}>
        <Container style={container}>
          <Heading style={heading}>Sign in to HackTheCart</Heading>
          <Text style={paragraph}>
            Click the button below to sign in. This link expires in{" "}
            {expiresInMinutes} minutes and can only be used once.
          </Text>
          <Section style={{ textAlign: "center", margin: "28px 0" }}>
            <Button href={magicLink} style={button}>
              Sign in to HackTheCart
            </Button>
          </Section>
          <Hr style={{ borderColor: "#1f2a44" }} />
          <Text style={{ ...paragraph, fontSize: "13px" }}>
            <b>Security details</b>
            <br />
            Requested from: {ip}
            <br />
            Device: {userAgent}
          </Text>
          <Text style={{ ...paragraph, fontSize: "13px" }}>
            If you didn't request this, you can ignore this email — no action is
            needed and your account stays secure.
          </Text>
          <Text style={footer}>HackTheCart never asks for your password by email.</Text>
        </Container>
      </Body>
    </Html>
  );
}
