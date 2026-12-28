package api

import (
	"github.com/clmvlt/bananats/internal/connection"
	"github.com/gofiber/fiber/v2"
)

func (a *App) HandleIndexConnections(c *fiber.Ctx) error {
	connections, err := a.svc.ConnRepo.All()
	if err != nil {
		return a.logAndFiberError(c, err, 500)
	}
	connArray := make([]*connection.Connection, 0)
	for _, conn := range connections {
		connArray = append(connArray, conn)
	}
	return c.JSON(connArray)
}

func (a *App) HandleGetConnection(c *fiber.Ctx) error {
	if param(c, "id") == "" {
		return c.Status(422).JSON("id is required")
	}
	conn, err := a.svc.ConnRepo.GetById(param(c, "id"))
	if err != nil {
		return a.logAndFiberError(c, err, 404)
	}
	return c.JSON(conn)
}

func (a *App) HandleSaveConnection(c *fiber.Ctx) error {
	conn := &connection.Connection{}
	err := c.BodyParser(conn)
	if err != nil {
		return a.logAndFiberError(c, err, 422)
	}
	if param(c, "id") != "" {
		connToUpdate, err := a.svc.ConnRepo.GetById(param(c, "id"))
		if err != nil {
			return a.logAndFiberError(c, err, 404)
		}
		conn.Id = param(c, "id")
		conn.Subscriptions = connToUpdate.Subscriptions
	}
	conn, err = a.svc.ConnRepo.Save(conn)
	if err != nil {
		return a.logAndFiberError(c, err, 500)
	}
	err = a.svc.ConnPool.Refresh(conn.Id)
	if err != nil {
		return a.logAndFiberError(c, err, 500)
	}
	return c.JSON(conn)
}

func (a *App) HandleDeleteConnection(ctx *fiber.Ctx) error {
	if param(ctx, "id") == "" {
		return ctx.Status(422).JSON("id is required")
	}
	err := a.svc.ConnRepo.Remove(param(ctx, "id"))
	if err != nil {
		return ctx.Status(500).JSON(err.Error())
	}
	a.svc.ConnPool.Purge()
	return ctx.SendStatus(200)
}
