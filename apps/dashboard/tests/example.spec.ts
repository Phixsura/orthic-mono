import { expect, test } from '@playwright/test'

test('homepage has title', async ({ page }) => {
  await page.goto('/')

  await expect(page).toHaveTitle(/Orthic Dashboard/)
})

test('homepage displays heading', async ({ page }) => {
  await page.goto('/')

  await expect(page.locator('h1')).toContainText('Orthic Dashboard')
})
