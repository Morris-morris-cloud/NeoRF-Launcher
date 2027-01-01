// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'launch.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$NeoRFInstallerStreamEvent {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is NeoRFInstallerStreamEvent);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'NeoRFInstallerStreamEvent()';
}


}

/// @nodoc
class $NeoRFInstallerStreamEventCopyWith<$Res>  {
$NeoRFInstallerStreamEventCopyWith(NeoRFInstallerStreamEvent _, $Res Function(NeoRFInstallerStreamEvent) __);
}


/// Adds pattern-matching-related methods to [NeoRFInstallerStreamEvent].
extension NeoRFInstallerStreamEventPatterns on NeoRFInstallerStreamEvent {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( NeoRFInstallerStreamEvent_Event value)?  event,TResult Function( NeoRFInstallerStreamEvent_Completed value)?  completed,TResult Function( NeoRFInstallerStreamEvent_Failed value)?  failed,required TResult orElse(),}){
final _that = this;
switch (_that) {
case NeoRFInstallerStreamEvent_Event() when event != null:
return event(_that);case NeoRFInstallerStreamEvent_Completed() when completed != null:
return completed(_that);case NeoRFInstallerStreamEvent_Failed() when failed != null:
return failed(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( NeoRFInstallerStreamEvent_Event value)  event,required TResult Function( NeoRFInstallerStreamEvent_Completed value)  completed,required TResult Function( NeoRFInstallerStreamEvent_Failed value)  failed,}){
final _that = this;
switch (_that) {
case NeoRFInstallerStreamEvent_Event():
return event(_that);case NeoRFInstallerStreamEvent_Completed():
return completed(_that);case NeoRFInstallerStreamEvent_Failed():
return failed(_that);}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( NeoRFInstallerStreamEvent_Event value)?  event,TResult? Function( NeoRFInstallerStreamEvent_Completed value)?  completed,TResult? Function( NeoRFInstallerStreamEvent_Failed value)?  failed,}){
final _that = this;
switch (_that) {
case NeoRFInstallerStreamEvent_Event() when event != null:
return event(_that);case NeoRFInstallerStreamEvent_Completed() when completed != null:
return completed(_that);case NeoRFInstallerStreamEvent_Failed() when failed != null:
return failed(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function( NeoRFLaunchEventView event)?  event,TResult Function( String message)?  completed,TResult Function( String message)?  failed,required TResult orElse(),}) {final _that = this;
switch (_that) {
case NeoRFInstallerStreamEvent_Event() when event != null:
return event(_that.event);case NeoRFInstallerStreamEvent_Completed() when completed != null:
return completed(_that.message);case NeoRFInstallerStreamEvent_Failed() when failed != null:
return failed(_that.message);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function( NeoRFLaunchEventView event)  event,required TResult Function( String message)  completed,required TResult Function( String message)  failed,}) {final _that = this;
switch (_that) {
case NeoRFInstallerStreamEvent_Event():
return event(_that.event);case NeoRFInstallerStreamEvent_Completed():
return completed(_that.message);case NeoRFInstallerStreamEvent_Failed():
return failed(_that.message);}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function( NeoRFLaunchEventView event)?  event,TResult? Function( String message)?  completed,TResult? Function( String message)?  failed,}) {final _that = this;
switch (_that) {
case NeoRFInstallerStreamEvent_Event() when event != null:
return event(_that.event);case NeoRFInstallerStreamEvent_Completed() when completed != null:
return completed(_that.message);case NeoRFInstallerStreamEvent_Failed() when failed != null:
return failed(_that.message);case _:
  return null;

}
}

}

/// @nodoc


class NeoRFInstallerStreamEvent_Event extends NeoRFInstallerStreamEvent {
  const NeoRFInstallerStreamEvent_Event({required this.event}): super._();
  

 final  NeoRFLaunchEventView event;

/// Create a copy of NeoRFInstallerStreamEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$NeoRFInstallerStreamEvent_EventCopyWith<NeoRFInstallerStreamEvent_Event> get copyWith => _$NeoRFInstallerStreamEvent_EventCopyWithImpl<NeoRFInstallerStreamEvent_Event>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is NeoRFInstallerStreamEvent_Event&&(identical(other.event, event) || other.event == event));
}


@override
int get hashCode {
    return Object.hash(runtimeType,event);
}

@override
String toString() {
    return 'NeoRFInstallerStreamEvent.event(event: $event)';
}


}

/// @nodoc
abstract mixin class $NeoRFInstallerStreamEvent_EventCopyWith<$Res> implements $NeoRFInstallerStreamEventCopyWith<$Res> {
  factory $NeoRFInstallerStreamEvent_EventCopyWith(NeoRFInstallerStreamEvent_Event value, $Res Function(NeoRFInstallerStreamEvent_Event) _then) = _$NeoRFInstallerStreamEvent_EventCopyWithImpl;
@useResult
$Res call({
 NeoRFLaunchEventView event
});


$NeoRFLaunchEventViewCopyWith<$Res> get event;

}
/// @nodoc
class _$NeoRFInstallerStreamEvent_EventCopyWithImpl<$Res>
    implements $NeoRFInstallerStreamEvent_EventCopyWith<$Res> {
  _$NeoRFInstallerStreamEvent_EventCopyWithImpl(this._self, this._then);

  final NeoRFInstallerStreamEvent_Event _self;
  final $Res Function(NeoRFInstallerStreamEvent_Event) _then;

/// Create a copy of NeoRFInstallerStreamEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? event = null,}) {
  return _then(NeoRFInstallerStreamEvent_Event(
event: null == event ? _self.event : event // ignore: cast_nullable_to_non_nullable
as NeoRFLaunchEventView,
  ));
}

/// Create a copy of NeoRFInstallerStreamEvent
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$NeoRFLaunchEventViewCopyWith<$Res> get event {
  
  return $NeoRFLaunchEventViewCopyWith<$Res>(_self.event, (value) {
    return _then(_self.copyWith(event: value));
  });
}
}

/// @nodoc


class NeoRFInstallerStreamEvent_Completed extends NeoRFInstallerStreamEvent {
  const NeoRFInstallerStreamEvent_Completed({required this.message}): super._();
  

 final  String message;

/// Create a copy of NeoRFInstallerStreamEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$NeoRFInstallerStreamEvent_CompletedCopyWith<NeoRFInstallerStreamEvent_Completed> get copyWith => _$NeoRFInstallerStreamEvent_CompletedCopyWithImpl<NeoRFInstallerStreamEvent_Completed>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is NeoRFInstallerStreamEvent_Completed&&(identical(other.message, message) || other.message == message));
}


@override
int get hashCode {
    return Object.hash(runtimeType,message);
}

@override
String toString() {
    return 'NeoRFInstallerStreamEvent.completed(message: $message)';
}


}

/// @nodoc
abstract mixin class $NeoRFInstallerStreamEvent_CompletedCopyWith<$Res> implements $NeoRFInstallerStreamEventCopyWith<$Res> {
  factory $NeoRFInstallerStreamEvent_CompletedCopyWith(NeoRFInstallerStreamEvent_Completed value, $Res Function(NeoRFInstallerStreamEvent_Completed) _then) = _$NeoRFInstallerStreamEvent_CompletedCopyWithImpl;
@useResult
$Res call({
 String message
});




}
/// @nodoc
class _$NeoRFInstallerStreamEvent_CompletedCopyWithImpl<$Res>
    implements $NeoRFInstallerStreamEvent_CompletedCopyWith<$Res> {
  _$NeoRFInstallerStreamEvent_CompletedCopyWithImpl(this._self, this._then);

  final NeoRFInstallerStreamEvent_Completed _self;
  final $Res Function(NeoRFInstallerStreamEvent_Completed) _then;

/// Create a copy of NeoRFInstallerStreamEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? message = null,}) {
  return _then(NeoRFInstallerStreamEvent_Completed(
message: null == message ? _self.message : message // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class NeoRFInstallerStreamEvent_Failed extends NeoRFInstallerStreamEvent {
  const NeoRFInstallerStreamEvent_Failed({required this.message}): super._();
  

 final  String message;

/// Create a copy of NeoRFInstallerStreamEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$NeoRFInstallerStreamEvent_FailedCopyWith<NeoRFInstallerStreamEvent_Failed> get copyWith => _$NeoRFInstallerStreamEvent_FailedCopyWithImpl<NeoRFInstallerStreamEvent_Failed>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is NeoRFInstallerStreamEvent_Failed&&(identical(other.message, message) || other.message == message));
}


@override
int get hashCode {
    return Object.hash(runtimeType,message);
}

@override
String toString() {
    return 'NeoRFInstallerStreamEvent.failed(message: $message)';
}


}

/// @nodoc
abstract mixin class $NeoRFInstallerStreamEvent_FailedCopyWith<$Res> implements $NeoRFInstallerStreamEventCopyWith<$Res> {
  factory $NeoRFInstallerStreamEvent_FailedCopyWith(NeoRFInstallerStreamEvent_Failed value, $Res Function(NeoRFInstallerStreamEvent_Failed) _then) = _$NeoRFInstallerStreamEvent_FailedCopyWithImpl;
@useResult
$Res call({
 String message
});




}
/// @nodoc
class _$NeoRFInstallerStreamEvent_FailedCopyWithImpl<$Res>
    implements $NeoRFInstallerStreamEvent_FailedCopyWith<$Res> {
  _$NeoRFInstallerStreamEvent_FailedCopyWithImpl(this._self, this._then);

  final NeoRFInstallerStreamEvent_Failed _self;
  final $Res Function(NeoRFInstallerStreamEvent_Failed) _then;

/// Create a copy of NeoRFInstallerStreamEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? message = null,}) {
  return _then(NeoRFInstallerStreamEvent_Failed(
message: null == message ? _self.message : message // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc
mixin _$NeoRFLaunchStreamEvent {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is NeoRFLaunchStreamEvent);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'NeoRFLaunchStreamEvent()';
}


}

/// @nodoc
class $NeoRFLaunchStreamEventCopyWith<$Res>  {
$NeoRFLaunchStreamEventCopyWith(NeoRFLaunchStreamEvent _, $Res Function(NeoRFLaunchStreamEvent) __);
}


/// Adds pattern-matching-related methods to [NeoRFLaunchStreamEvent].
extension NeoRFLaunchStreamEventPatterns on NeoRFLaunchStreamEvent {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( NeoRFLaunchStreamEvent_Event value)?  event,TResult Function( NeoRFLaunchStreamEvent_Completed value)?  completed,TResult Function( NeoRFLaunchStreamEvent_Failed value)?  failed,required TResult orElse(),}){
final _that = this;
switch (_that) {
case NeoRFLaunchStreamEvent_Event() when event != null:
return event(_that);case NeoRFLaunchStreamEvent_Completed() when completed != null:
return completed(_that);case NeoRFLaunchStreamEvent_Failed() when failed != null:
return failed(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( NeoRFLaunchStreamEvent_Event value)  event,required TResult Function( NeoRFLaunchStreamEvent_Completed value)  completed,required TResult Function( NeoRFLaunchStreamEvent_Failed value)  failed,}){
final _that = this;
switch (_that) {
case NeoRFLaunchStreamEvent_Event():
return event(_that);case NeoRFLaunchStreamEvent_Completed():
return completed(_that);case NeoRFLaunchStreamEvent_Failed():
return failed(_that);}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( NeoRFLaunchStreamEvent_Event value)?  event,TResult? Function( NeoRFLaunchStreamEvent_Completed value)?  completed,TResult? Function( NeoRFLaunchStreamEvent_Failed value)?  failed,}){
final _that = this;
switch (_that) {
case NeoRFLaunchStreamEvent_Event() when event != null:
return event(_that);case NeoRFLaunchStreamEvent_Completed() when completed != null:
return completed(_that);case NeoRFLaunchStreamEvent_Failed() when failed != null:
return failed(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function( NeoRFLaunchEventView event)?  event,TResult Function( NeoRFLaunchHandleView handle)?  completed,TResult Function( String message)?  failed,required TResult orElse(),}) {final _that = this;
switch (_that) {
case NeoRFLaunchStreamEvent_Event() when event != null:
return event(_that.event);case NeoRFLaunchStreamEvent_Completed() when completed != null:
return completed(_that.handle);case NeoRFLaunchStreamEvent_Failed() when failed != null:
return failed(_that.message);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function( NeoRFLaunchEventView event)  event,required TResult Function( NeoRFLaunchHandleView handle)  completed,required TResult Function( String message)  failed,}) {final _that = this;
switch (_that) {
case NeoRFLaunchStreamEvent_Event():
return event(_that.event);case NeoRFLaunchStreamEvent_Completed():
return completed(_that.handle);case NeoRFLaunchStreamEvent_Failed():
return failed(_that.message);}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function( NeoRFLaunchEventView event)?  event,TResult? Function( NeoRFLaunchHandleView handle)?  completed,TResult? Function( String message)?  failed,}) {final _that = this;
switch (_that) {
case NeoRFLaunchStreamEvent_Event() when event != null:
return event(_that.event);case NeoRFLaunchStreamEvent_Completed() when completed != null:
return completed(_that.handle);case NeoRFLaunchStreamEvent_Failed() when failed != null:
return failed(_that.message);case _:
  return null;

}
}

}

/// @nodoc


class NeoRFLaunchStreamEvent_Event extends NeoRFLaunchStreamEvent {
  const NeoRFLaunchStreamEvent_Event({required this.event}): super._();
  

 final  NeoRFLaunchEventView event;

/// Create a copy of NeoRFLaunchStreamEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$NeoRFLaunchStreamEvent_EventCopyWith<NeoRFLaunchStreamEvent_Event> get copyWith => _$NeoRFLaunchStreamEvent_EventCopyWithImpl<NeoRFLaunchStreamEvent_Event>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is NeoRFLaunchStreamEvent_Event&&(identical(other.event, event) || other.event == event));
}


@override
int get hashCode {
    return Object.hash(runtimeType,event);
}

@override
String toString() {
    return 'NeoRFLaunchStreamEvent.event(event: $event)';
}


}

/// @nodoc
abstract mixin class $NeoRFLaunchStreamEvent_EventCopyWith<$Res> implements $NeoRFLaunchStreamEventCopyWith<$Res> {
  factory $NeoRFLaunchStreamEvent_EventCopyWith(NeoRFLaunchStreamEvent_Event value, $Res Function(NeoRFLaunchStreamEvent_Event) _then) = _$NeoRFLaunchStreamEvent_EventCopyWithImpl;
@useResult
$Res call({
 NeoRFLaunchEventView event
});


$NeoRFLaunchEventViewCopyWith<$Res> get event;

}
/// @nodoc
class _$NeoRFLaunchStreamEvent_EventCopyWithImpl<$Res>
    implements $NeoRFLaunchStreamEvent_EventCopyWith<$Res> {
  _$NeoRFLaunchStreamEvent_EventCopyWithImpl(this._self, this._then);

  final NeoRFLaunchStreamEvent_Event _self;
  final $Res Function(NeoRFLaunchStreamEvent_Event) _then;

/// Create a copy of NeoRFLaunchStreamEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? event = null,}) {
  return _then(NeoRFLaunchStreamEvent_Event(
event: null == event ? _self.event : event // ignore: cast_nullable_to_non_nullable
as NeoRFLaunchEventView,
  ));
}

/// Create a copy of NeoRFLaunchStreamEvent
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$NeoRFLaunchEventViewCopyWith<$Res> get event {
  
  return $NeoRFLaunchEventViewCopyWith<$Res>(_self.event, (value) {
    return _then(_self.copyWith(event: value));
  });
}
}

/// @nodoc


class NeoRFLaunchStreamEvent_Completed extends NeoRFLaunchStreamEvent {
  const NeoRFLaunchStreamEvent_Completed({required this.handle}): super._();
  

 final  NeoRFLaunchHandleView handle;

/// Create a copy of NeoRFLaunchStreamEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$NeoRFLaunchStreamEvent_CompletedCopyWith<NeoRFLaunchStreamEvent_Completed> get copyWith => _$NeoRFLaunchStreamEvent_CompletedCopyWithImpl<NeoRFLaunchStreamEvent_Completed>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is NeoRFLaunchStreamEvent_Completed&&(identical(other.handle, handle) || other.handle == handle));
}


@override
int get hashCode {
    return Object.hash(runtimeType,handle);
}

@override
String toString() {
    return 'NeoRFLaunchStreamEvent.completed(handle: $handle)';
}


}

/// @nodoc
abstract mixin class $NeoRFLaunchStreamEvent_CompletedCopyWith<$Res> implements $NeoRFLaunchStreamEventCopyWith<$Res> {
  factory $NeoRFLaunchStreamEvent_CompletedCopyWith(NeoRFLaunchStreamEvent_Completed value, $Res Function(NeoRFLaunchStreamEvent_Completed) _then) = _$NeoRFLaunchStreamEvent_CompletedCopyWithImpl;
@useResult
$Res call({
 NeoRFLaunchHandleView handle
});




}
/// @nodoc
class _$NeoRFLaunchStreamEvent_CompletedCopyWithImpl<$Res>
    implements $NeoRFLaunchStreamEvent_CompletedCopyWith<$Res> {
  _$NeoRFLaunchStreamEvent_CompletedCopyWithImpl(this._self, this._then);

  final NeoRFLaunchStreamEvent_Completed _self;
  final $Res Function(NeoRFLaunchStreamEvent_Completed) _then;

/// Create a copy of NeoRFLaunchStreamEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? handle = null,}) {
  return _then(NeoRFLaunchStreamEvent_Completed(
handle: null == handle ? _self.handle : handle // ignore: cast_nullable_to_non_nullable
as NeoRFLaunchHandleView,
  ));
}


}

/// @nodoc


class NeoRFLaunchStreamEvent_Failed extends NeoRFLaunchStreamEvent {
  const NeoRFLaunchStreamEvent_Failed({required this.message}): super._();
  

 final  String message;

/// Create a copy of NeoRFLaunchStreamEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$NeoRFLaunchStreamEvent_FailedCopyWith<NeoRFLaunchStreamEvent_Failed> get copyWith => _$NeoRFLaunchStreamEvent_FailedCopyWithImpl<NeoRFLaunchStreamEvent_Failed>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is NeoRFLaunchStreamEvent_Failed&&(identical(other.message, message) || other.message == message));
}


@override
int get hashCode {
    return Object.hash(runtimeType,message);
}

@override
String toString() {
    return 'NeoRFLaunchStreamEvent.failed(message: $message)';
}


}

/// @nodoc
abstract mixin class $NeoRFLaunchStreamEvent_FailedCopyWith<$Res> implements $NeoRFLaunchStreamEventCopyWith<$Res> {
  factory $NeoRFLaunchStreamEvent_FailedCopyWith(NeoRFLaunchStreamEvent_Failed value, $Res Function(NeoRFLaunchStreamEvent_Failed) _then) = _$NeoRFLaunchStreamEvent_FailedCopyWithImpl;
@useResult
$Res call({
 String message
});




}
/// @nodoc
class _$NeoRFLaunchStreamEvent_FailedCopyWithImpl<$Res>
    implements $NeoRFLaunchStreamEvent_FailedCopyWith<$Res> {
  _$NeoRFLaunchStreamEvent_FailedCopyWithImpl(this._self, this._then);

  final NeoRFLaunchStreamEvent_Failed _self;
  final $Res Function(NeoRFLaunchStreamEvent_Failed) _then;

/// Create a copy of NeoRFLaunchStreamEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? message = null,}) {
  return _then(NeoRFLaunchStreamEvent_Failed(
message: null == message ? _self.message : message // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

// dart format on
