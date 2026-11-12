package eu.makoclient.oracle.mixin;

import net.minecraft.entity.Entity;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.gen.Accessor;

@Mixin(Entity.class)
public interface EntityAccessor {
	@Accessor("distanceTraveled")
	float makoStepDistance();

	@Accessor("field_3233")
	int makoNextStep();

	@Accessor("touchingWater")
	boolean makoTouchingWater();
}
