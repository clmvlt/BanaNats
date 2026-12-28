package api

import (
	"github.com/clmvlt/bananats/internal/connection"
	"github.com/gofiber/fiber/v2"
	"github.com/nats-io/nats.go"
)

func (a *App) HandleIndexSubscriptions(c *fiber.Ctx) error {
	if param(c, "id") == "" {
		return c.Status(422).JSON("id is required")
	}
	conn, err := a.svc.ConnRepo.GetById(param(c, "id"))
	if err != nil {
		return a.logAndFiberError(c, err, 404)
	}
	if conn.Subscriptions == nil {
		return c.JSON(make([]connection.Subscription, 0))
	}
	return c.JSON(conn.Subscriptions)
}

func (a *App) HandleUpdateSubscriptions(c *fiber.Ctx) error {
	if param(c, "id") == "" {
		return c.Status(422).JSON("id is required")
	}
	conn, err := a.svc.ConnRepo.GetById(param(c, "id"))
	if err != nil {
		return a.logAndFiberError(c, err, 404)
	}
	var subs []connection.Subscription
	err = c.BodyParser(&subs)
	if err != nil {
		return a.logAndFiberError(c, err, 422)
	}
	conn.Subscriptions = subs
	conn, err = a.svc.ConnRepo.Save(conn)
	if err != nil {
		return a.logAndFiberError(c, err, 500)
	}
	return c.JSON(conn.Subscriptions)
}

func (a *App) HandlePublish(c *fiber.Ctx) error {
	if param(c, "id") == "" {
		return c.Status(422).JSON("id is required")
	}
	conn, err := a.svc.ConnPool.Get(param(c, "id"))
	if err != nil {
		return a.logAndFiberError(c, err, 404)
	}
	pubReq := &msgReq{}
	err = c.BodyParser(pubReq)
	if err != nil {
		return a.logAndFiberError(c, err, 422)
	}

	msg := nats.NewMsg(pubReq.Subject)
	msg.Header = pubReq.Headers
	msg.Data = pubReq.Payload
	err = conn.PublishMsg(msg)
	if err != nil {
		return a.logAndFiberError(c, err, 500)
	}
	return c.SendStatus(200)
}
