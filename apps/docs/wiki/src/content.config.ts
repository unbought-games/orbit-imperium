import { defineCollection } from 'astro:content'
import { glob } from 'astro/loaders'
import { z } from 'astro/zod'

export const collections = {
  articles: defineCollection({
    loader: glob({ pattern: '**/*.md', base: './content' }),
    schema: z.object({
      title: z.string().min(1),
      shortTitle: z.string().optional(),
      summary: z.string().min(1).optional(),
      art: z.string().optional(),
      aliases: z.array(z.string()).default([]),
      related: z.array(z.string()).default([]),
      compare: z.string().optional(),
      author: z.string().optional(),
      order: z.number().default(100),
    }),
  }),
}
