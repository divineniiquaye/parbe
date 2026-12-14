import {
  Accordion,
  AccordionHeader,
  AccordionItem,
  AccordionPanel,
  AccordionTrigger,
  Card,
} from "@superhost/ui";

import { faq } from "../content";
import { SectionIntro } from "./section-intro";

export function Faq() {
  return (
    <section
      id="faq"
      aria-labelledby="faq-title"
      className="mx-auto max-w-[calc(var(--container-page)+3rem)] px-4 pb-20 md:px-6"
    >
      <SectionIntro label={faq.label} title={faq.title} id="faq-title" />
      <Card className="mt-10">
        <Accordion>
          {faq.items.map((item, index) => (
            <AccordionItem key={item.q} value={`faq-${index}`}>
              <AccordionHeader>
                <AccordionTrigger className="text-subheading-lg">{item.q}</AccordionTrigger>
              </AccordionHeader>
              <AccordionPanel className="pb-5 pr-10">{item.a}</AccordionPanel>
            </AccordionItem>
          ))}
        </Accordion>
      </Card>
    </section>
  );
}
